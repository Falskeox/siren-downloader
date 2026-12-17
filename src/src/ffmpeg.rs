use anyhow::{bail, Context, Result};
use reqwest::get;
use serde::Serialize;
use std::env;
use std::fs::{create_dir_all, remove_file, rename, File};
use std::io::copy;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use tauri_plugin_shell::ShellExt;
use tokio::io::AsyncWriteExt;

#[derive(Clone, Serialize)]
pub struct DownloadProgress {
    stage: &'static str,
    downloaded: u64,
    total: Option<u64>,
}

fn find_ffmpeg_in_paths(paths: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let paths = paths?;
    let executable = if cfg!(target_os = "windows") {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };

    env::split_paths(&paths)
        .map(|directory| directory.join(executable))
        .find(|path| path.is_file())
}

// 获取 FFmpeg 路径
pub fn get_ffmpeg_path(app: &AppHandle) -> Result<String> {
    if cfg!(target_os = "windows") {
        let config_dir = app.path().app_data_dir().context("Cannot access app folder")?;
        let ffmpeg_path = config_dir.join("bin").join("ffmpeg.exe");
        if ffmpeg_path.is_file() {
            Ok(ffmpeg_path.to_string_lossy().to_string())
        } else if let Some(path) = find_ffmpeg_in_paths(env::var_os("PATH")) {
            Ok(path.to_string_lossy().to_string())
        } else {
            bail!("FFmpeg is not installed. Install it, or use Download FFmpeg in Settings")
        }
    } else if cfg!(target_os = "macos") {
        if let Some(path) = find_ffmpeg_in_paths(env::var_os("PATH")) {
            return Ok(path.to_string_lossy().to_string());
        }

        let paths = ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"];
        for p in paths {
            if Path::new(p).is_file() {
                return Ok(p.to_string());
            }
        }
        bail!("Install FFmpeg with Homebrew first: brew install ffmpeg");
    } else {
        Ok(find_ffmpeg_in_paths(env::var_os("PATH"))
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_else(|| "ffmpeg".to_string()))
    }
}

// 检查 FFmpeg 版本
pub async fn check_ffmpeg_version(app: &AppHandle, ffmpeg_path: &str) -> Result<String> {
    let output = app
        .shell()
        .command(ffmpeg_path)
        .args(["-version"])
        .output()
        .await
        .context("Failed to run FFmpeg")?;

    if !output.status.success() {
        if cfg!(target_os = "macos") {
            bail!("FFmpeg is not installed. Install it with Homebrew: brew install ffmpeg");
        } else {
            bail!("Failed to run FFmpeg");
        }
    }

    let version = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("Could not get FFmpeg version")
        .to_string();

    println!("[FFmpeg] {}", version);
    Ok(version)
}

// 下载 FFmpeg
pub async fn download_ffmpeg(
    app: &AppHandle,
    on_progress: Channel<DownloadProgress>,
) -> Result<()> {
    let bin_dir = app
        .path()
        .app_data_dir()
        .context("Cannot access app folder")?
        .join("bin");
    create_dir_all(&bin_dir).context("Failed to create bin folder")?;

    let ffmpeg_path = bin_dir.join("ffmpeg.exe");
    let ffmpeg_new_path = bin_dir.join("ffmpeg_new.exe");
    let temp_7z_path = bin_dir.join("ffmpeg_temp.7z");

    // 下载 7z 到临时文件
    println!("[FFmpeg] 开始下载 FFmpeg");
    let mut response = get("https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.7z")
        .await
        .context("Failed to download FFmpeg")?
        .error_for_status()
        .context("Failed to download FFmpeg")?;
    let mut progress = DownloadProgress {
        stage: "downloading",
        downloaded: 0,
        total: response.content_length().filter(|total| *total > 0),
    };
    // 页面关闭时仍继续安装，进度通知失败不影响下载。
    let _ = on_progress.send(progress.clone());
    let mut temp_file = tokio::fs::File::create(&temp_7z_path)
        .await
        .context("Failed to create temp file")?;
    let mut last_update = Instant::now();
    while let Some(chunk) = response.chunk().await.context("Download interrupted")? {
        temp_file
            .write_all(&chunk)
            .await
            .context("Failed to write temp file")?;
        progress.downloaded += chunk.len() as u64;
        if last_update.elapsed() >= Duration::from_millis(100) {
            let _ = on_progress.send(progress.clone());
            last_update = Instant::now();
        }
    }
    temp_file.flush().await.context("Failed to write temp file")?;
    drop(temp_file);

    // 从临时文件解压出 ffmpeg.exe
    println!("[FFmpeg] 开始解压 FFmpeg");
    progress.stage = "extracting";
    let _ = on_progress.send(progress);
    let temp_file = File::open(&temp_7z_path).context("Failed to open temp file")?;
    sevenz_rust::decompress_with_extract_fn(temp_file, &bin_dir, |entry, reader, _| {
        if entry.name().ends_with("ffmpeg.exe") {
            copy(reader, &mut File::create(&ffmpeg_new_path)?)?;
        }
        Ok(false)
    })
    .context("Failed to extract FFmpeg")?;

    // 清理临时文件并替换旧版本
    remove_file(&temp_7z_path).ok();
    remove_file(&ffmpeg_path).ok();
    rename(&ffmpeg_new_path, &ffmpeg_path).context("Failed to rename file")?;

    println!("[FFmpeg] FFmpeg 下载成功");
    Ok(())
}

// 删除 FFmpeg
pub async fn delete_ffmpeg(app: &AppHandle) -> Result<()> {
    let config_dir = app.path().app_data_dir().context("Cannot access app folder")?;
    let ffmpeg_path = config_dir.join("bin").join("ffmpeg.exe");

    if !ffmpeg_path.exists() {
        bail!("FFmpeg not found");
    }

    remove_file(&ffmpeg_path).context("Failed to delete FFmpeg")?;
    println!("[FFmpeg] FFmpeg 已删除");
    Ok(())
}
