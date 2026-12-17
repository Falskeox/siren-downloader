use crate::api::fetch_song_detail;
use crate::config::{load_app_config, load_music_data, save_music_data};
use crate::cover::get_cover_path;
use crate::ffmpeg::get_ffmpeg_path;
use crate::utils::{fix_filename, fix_folder_name};
use anyhow::{bail, Context, Result};
use futures::StreamExt;
use id3::frame::{Frame, Picture, PictureType};
use id3::{Tag, TagLike, Version};
use image::ImageReader;
use metaflac::block::PictureType as FlacPictureType;
use metaflac::Tag as FlacTag;
use reqwest::get;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::fs::{create_dir_all, remove_file, write, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
use tauri_plugin_shell::ShellExt;
use tokio::fs as async_fs;
use tokio::io::AsyncWriteExt;

// 下载单首歌曲
async fn download_one_music(app: &AppHandle, song_id: &str) -> Result<()> {
    let config = load_app_config(app).await?;

    // 检查下载路径
    let download_path = Path::new(&config.download_path);
    if download_path.as_os_str().is_empty() {
        bail!("Set a download folder in Settings first");
    }

    // 检查 FFmpeg
    let ffmpeg_path = get_ffmpeg_path(app)?;

    // 获取本地歌曲数据并构建索引
    let mut songs = load_music_data(app).await?;
    let song_map: HashMap<&str, usize> = songs
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.as_str(), i))
        .collect();
    let song_idx = *song_map
        .get(song_id)
        .context("Song not found locally. Refresh the song list first")?;
    let song = songs[song_idx].clone();

    // 获取下载链接、歌词链接和扩展名
    println!("[Download] 获取歌曲信息: {}", song.title);
    let song_detail = fetch_song_detail(song_id).await?;
    let lyric_url = song_detail["lyricUrl"].as_str().unwrap_or("");
    let source_url = song_detail["sourceUrl"]
        .as_str()
        .context("Failed to get download link")?;
    let mut format = source_url
        .rsplit('.')
        .next()
        .expect("Failed to get file extension")
        .to_lowercase();

    // 检查网易云封面，必须存在，否则说明歌曲信息获取有误
    println!("[Download] 获取歌曲封面: {}", song.title);
    // Prefer the NetEase cover; fall back to the Siren website's cover if NetEase was unavailable
    let url = if song.cover_ncm.is_empty() { &song.cover_siren } else { &song.cover_ncm };
    if url.is_empty() {
        bail!("No cover found for this album. Click Refresh song list and try again");
    }

    // 获取封面尺寸
    let cover_path = get_cover_path(app, &song.album_id, url).await?;
    let file = File::open(&cover_path).context("Failed to open cover file")?;
    let reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .context("Failed to read cover format")?;
    let (width, height) = reader.into_dimensions().context("Failed to get cover size")?;

    // 分辨率大于 1500 则缩小，保存到当前封面目录
    let cover_data = if width > 1500 || height > 1500 {
        let resized_cover_path =
            cover_path.with_file_name(format!("{}_resized.jpg", song.album_id));
        let output = app
            .shell()
            .command(&ffmpeg_path)
            .args([
                "-i",
                cover_path.to_str().context("Invalid cover path")?,
                "-vf",
                "scale=1500:1500:force_original_aspect_ratio=decrease",
                "-q:v",
                "3",
                "-y",
                resized_cover_path.to_str().context("Invalid resized cover path")?,
                "-loglevel",
                "error",
            ])
            .output()
            .await
            .context("Failed to resize cover")?;
        if !output.status.success() {
            bail!("Failed to resize cover: {}", String::from_utf8_lossy(&output.stderr));
        }

        // 读取缩放后的文件数据
        let data = async_fs::read(&resized_cover_path)
            .await
            .context("Failed to read resized cover")?;

        // 删除缩放后的文件
        let _ = remove_file(&resized_cover_path);

        data
    } else {
        async_fs::read(&cover_path)
            .await
            .context("Failed to read cover")?
    };

    // 根据配置格式化专辑文件夹名称
    let album_folder = match config.custom_album.as_str() {
        _ if song.publish.is_empty() => song.album_title.clone(),
        "year" => {
            let year = song.publish.get(..4).unwrap_or("");
            format!("[{}] {}", year, song.album_title)
        }
        "lite" => {
            let yy = song.publish.get(2..4).unwrap_or("");
            let mm = song.publish.get(5..7).unwrap_or("");
            let dd = song.publish.get(8..10).unwrap_or("");
            format!("[{}{}{}] {}", yy, mm, dd, song.album_title)
        }
        "full" => {
            let date = song.publish.get(..10).unwrap_or("");
            format!("[{}] {}", date, song.album_title)
        }
        _ => song.album_title.clone(),
    };

    // 构建文件路径
    let folder_path = PathBuf::from(&config.download_path).join(fix_folder_name(&album_folder));
    create_dir_all(&folder_path).context("Cannot create download folder")?;
    let base_path = folder_path.join(fix_filename(&song.title));

    // 先创建空的歌曲文件
    println!("[Download] 开始下载歌曲: {}", song.title);
    let response = get(source_url).await.context("Failed to download song file")?;
    let total_size = response.content_length().unwrap_or(0);
    let file_path = base_path.with_extension(&format);
    let mut file = async_fs::File::create(&file_path)
        .await
        .context("Failed to create song file")?;

    // 分块写入歌曲数据
    let mut downloaded: u64 = 0;
    let mut last_progress: u32 = 0;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("Download interrupted")?;
        file.write_all(&chunk).await.context("Failed to write file")?;
        downloaded += chunk.len() as u64;

        if total_size > 0 {
            let progress = (downloaded * 100 / total_size) as u32;
            if progress >= last_progress + 2 || progress == 100 {
                last_progress = progress;
                let _ = app.emit(
                    "download-single-progress",
                    json!({
                        "song_id": song_id,
                        "progress": progress
                    }),
                );
            }
        }
    }

    file.flush().await.context("Failed to finish writing file")?;

    // 如果开启歌词下载，且存在歌词链接，则下载并保存为 LRC 文件
    if config.download_lyrics && !lyric_url.is_empty() {
        println!("[Download] 开始下载歌词: {}", song.title);
        write(
            base_path.with_extension("lrc"),
            get(lyric_url)
                .await
                .context("Failed to download lyrics")?
                .text()
                .await
                .context("Failed to read lyrics")?,
        )
        .context("Failed to save lyrics")?;
    }

    // WAV 需要转换为 FLAC
    if format == "wav" {
        println!("[Download] 转换歌曲格式: {}", song.title);
        let output = app
            .shell()
            .command(&ffmpeg_path)
            .args([
                "-i",
                base_path
                    .with_extension("wav")
                    .to_str()
                    .context("Invalid WAV path")?,
                "-codec:a",
                "flac",
                "-level",
                "0",
                "-y",
                base_path
                    .with_extension("flac")
                    .to_str()
                    .context("Invalid FLAC path")?,
                "-loglevel",
                "error",
            ])
            .output()
            .await
            .context(format!("Failed to convert song: {}", song.title))?;
        if !output.status.success() {
            bail!("Failed to convert song: {}", String::from_utf8_lossy(&output.stderr));
        }
        format = "flac".to_string();
        if let Err(e) = remove_file(base_path.with_extension("wav")) {
            println!("[Download] 删除 WAV 失败，请手动删除: {}", e);
        }
    }

    // 写入元数据
    println!("[Download] 写入歌曲元数据: {}", song.title);
    let song_path = base_path.with_extension(&format);
    let publish_date = match config.id3_date_format.as_str() {
        "full" => &song.publish,
        _ => &song.publish[..song.publish.len().min(4)],
    };
    if format == "mp3" {
        let mut tag = Tag::new();
        tag.set_title(&song.title);
        tag.set_artist("塞壬唱片-MSR");
        tag.set_album(&song.album_title);
        tag.set_album_artist("塞壬唱片-MSR");
        tag.set_disc(1);
        tag.set_track(song.track as u32);
        if !publish_date.is_empty() {
            tag.add_frame(Frame::text("TDRC", publish_date));
        }
        tag.set_genre("Arknights");
        tag.add_frame(Picture {
            mime_type: "image/jpeg".to_string(),
            picture_type: PictureType::CoverFront,
            description: String::new(),
            data: cover_data,
        });
        tag.write_to_path(&song_path, Version::Id3v24)
            .context(format!("Failed to write tags: {}", song.title))?;
    } else if format == "flac" {
        let mut tag = FlacTag::read_from_path(&song_path).context("Failed to read FLAC tags")?;
        let comments = tag.vorbis_comments_mut();
        comments.set_title(vec![song.title.clone()]);
        comments.set_artist(vec!["塞壬唱片-MSR".to_string()]);
        comments.set_album(vec![song.album_title.clone()]);
        comments.set_album_artist(vec!["塞壬唱片-MSR".to_string()]);
        comments.set("DISCNUMBER", vec!["1"]);
        comments.set_track(song.track as u32);
        if !publish_date.is_empty() {
            comments.set("DATE", vec![publish_date]);
        }
        comments.set_genre(vec!["Arknights".to_string()]);
        tag.add_picture("image/jpeg", FlacPictureType::CoverFront, cover_data);
        tag.write_to_path(&song_path)
            .context(format!("Failed to write tags: {}", song.title))?;
    } else {
        bail!(
            "This version cannot write tags for {} files. Please report it on GitHub Issues",
            format.to_uppercase()
        );
    }

    // 更新本地 JSON 中的下载状态
    songs[song_idx].download = true;
    save_music_data(app, &songs).await?;
    println!("[Download] 下载完成: {}", song.title);

    Ok(())
}

// 下载歌曲
pub async fn download_music(
    app: &AppHandle,
    song_ids: Option<&[String]>,
) -> Result<(usize, usize)> {
    let songs = load_music_data(app).await?;
    let queue: Vec<(String, String)> = match song_ids {
        Some(song_ids) => {
            let song_titles: HashMap<&str, &str> = songs
                .iter()
                .map(|song| (song.id.as_str(), song.title.as_str()))
                .collect();
            let mut seen = HashSet::new();

            song_ids
                .iter()
                .filter_map(|song_id| {
                    let song_id = song_id.as_str();
                    if !seen.insert(song_id) {
                        return None;
                    }

                    song_titles
                        .get(song_id)
                        .map(|title| (song_id.to_string(), (*title).to_string()))
                })
                .collect()
        }
        None => {
            let config = load_app_config(app).await?;
            songs
                .iter()
                .filter(|song| {
                    !song.download && (config.download_instrumental || !song.instrumental)
                })
                .map(|song| (song.id.clone(), song.title.clone()))
                .collect()
        }
    };

    let total = queue.len();
    if total == 0 {
        return Ok((0, 0));
    }

    // 获取并发下载数量配置
    let config = load_app_config(app).await?;
    let concurrent_downloads = config.concurrent_downloads.clamp(1, 10);

    let mut success_count = 0;
    let mut fail_count = 0;

    // 将 queue 转换为 owned 数据
    let queue_owned: Vec<(usize, String, String)> = queue
        .iter()
        .enumerate()
        .map(|(i, (song_id, song_title))| (i, song_id.clone(), song_title.clone()))
        .collect();

    // 使用 futures 的 stream 实现并发下载
    use futures::stream;
    let results: Vec<_> = stream::iter(queue_owned)
        .map(|(i, song_id, song_title)| {
            let app = app.clone();

            async move {
                // 发送开始事件
                let _ = app.emit(
                    "download-progress",
                    json!({
                        "current": i + 1,
                        "total": total,
                        "song_id": song_id,
                        "song_title": song_title,
                        "stage": "start"
                    }),
                );

                // 执行下载
                let result = download_one_music(&app, &song_id).await;
                let success = result.is_ok();

                // 发送完成事件
                let _ = app.emit(
                    "download-progress",
                    json!({
                        "current": i + 1,
                        "total": total,
                        "song_id": song_id,
                        "song_title": song_title,
                        "success": success,
                        "stage": "complete"
                    }),
                );

                (i, success, result)
            }
        })
        .buffer_unordered(concurrent_downloads)
        .collect()
        .await;

    // 统计结果
    for (i, success, result) in results {
        if success {
            success_count += 1;
        } else {
            fail_count += 1;
        }

        // 如果只有一首歌且失败，抛出错误
        if total == 1 && i == 0 {
            result?;
        }
    }

    Ok((success_count, fail_count))
}
