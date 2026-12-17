import { Channel, invoke } from "@tauri-apps/api/core"
import { appDataDir } from "@tauri-apps/api/path"
import { open } from "@tauri-apps/plugin-dialog"
import { openPath } from "@tauri-apps/plugin-opener"
import { platform } from "@tauri-apps/plugin-os"
import { useEffect, useState } from "react"
import { Button } from "@/components/button"
import { Input } from "@/components/input"
import { Select } from "@/components/select"
import { SettingsItem } from "@/components/settings"
import { cn } from "@/utils/cn"
import { getConfig, resetConfig, saveConfig } from "@/utils/config"
import { useAppStore } from "@/utils/store"

const ffmpegMessages = {
  connecting: "Connecting to download server...",
  extracting: "Downloaded, extracting...",
  checking: "Checking FFmpeg version...",
}

export function SettingsPage() {
  const { songList, setAllSongStatuses } = useAppStore()
  const [config, setConfig] = useState(null)
  const [status, setStatus] = useState(null)
  const [ffmpegMessage, setFFmpegMessage] = useState(null)
  const [isUpdatingDownloadStatus, setIsUpdatingDownloadStatus] = useState(false)

  // 加载配置
  useEffect(() => {
    getConfig()
      .then(setConfig)
      .catch((error) => {
        setStatus({ type: "error", message: `Failed to load settings: ${error}` })
      })
  }, [])

  // 处理配置项改变
  const handleChange = (key, value) => {
    setConfig({ ...config, [key]: value })
  }

  // 获取 FFmpeg 版本
  const handleCheckVersion = async () => {
    try {
      const version = await invoke("get_ffmpeg_version")
      setStatus({ type: "default", message: `Installed version: ${version}` })
    } catch (error) {
      setStatus({ type: "error", message: error })
    }
  }

  // 下载 FFmpeg
  const handleDownloadFFmpeg = async () => {
    setFFmpegMessage(ffmpegMessages.connecting)
    try {
      const onProgress = new Channel()
      onProgress.onmessage = ({ stage, downloaded, total }) => {
        if (stage !== "downloading") {
          setFFmpegMessage(ffmpegMessages[stage])
          return
        }

        const downloadedMB = (downloaded / 1024 / 1024).toFixed(1)
        const totalSize = total ? ` / ${(total / 1024 / 1024).toFixed(1)} MB` : ""
        setFFmpegMessage(`Downloading FFmpeg: ${downloadedMB} MB${totalSize}`)
      }
      await invoke("download_ffmpeg", { onProgress })
      setFFmpegMessage(ffmpegMessages.checking)
      const version = await invoke("get_ffmpeg_version")
      setStatus({ type: "default", message: `Download successful: ${version}` })
    } catch (error) {
      setStatus({ type: "error", message: `Download failed: ${error}` })
    } finally {
      setFFmpegMessage(null)
    }
  }

  // 删除 FFmpeg
  const handleDeleteFFmpeg = async () => {
    try {
      await invoke("delete_ffmpeg")
      setStatus({ type: "default", message: "FFmpeg deleted" })
    } catch (error) {
      setStatus({ type: "error", message: `Delete failed: ${error}` })
    }
  }

  // 选择下载文件夹
  const handleSelectFolder = async () => {
    try {
      const selected = await open({ directory: true, multiple: false })
      if (selected) {
        handleChange("download_path", selected)
        setStatus({ type: "warning", message: "Download folder set. Click Save settings to apply" })
      }
    } catch (error) {
      setStatus({ type: "error", message: `Could not select folder: ${error}` })
    }
  }

  // 打开配置文件夹
  const handleOpenConfig = async () => {
    try {
      const configDir = await appDataDir()
      await openPath(configDir)
    } catch (error) {
      setStatus({ type: "error", message: `Could not open: ${error}` })
    }
  }

  // 重置配置
  const handleReset = async () => {
    try {
      await resetConfig()
      setConfig(await getConfig())
      setStatus({ type: "warning", message: "Reset to defaults. Click Save settings to apply" })
    } catch (error) {
      setStatus({ type: "error", message: `Reset failed: ${error}` })
    }
  }

  // 批量更新歌曲下载状态
  const handleSetAllDownloadStatus = async (downloaded) => {
    setIsUpdatingDownloadStatus(true)
    try {
      const changed = await invoke("set_all_download_status", { downloaded })
      if (changed > 0) {
        setAllSongStatuses(downloaded)
      }

      setStatus({
        type: "default",
        message:
          changed === 0
            ? `All songs are already marked as ${downloaded ? "downloaded" : "not downloaded"}`
            : `Marked ${changed} songs as ${downloaded ? "downloaded" : "not downloaded"}`,
      })
    } catch (error) {
      setStatus({ type: "error", message: `Bulk update failed: ${error}` })
    } finally {
      setIsUpdatingDownloadStatus(false)
    }
  }

  // 保存配置
  const handleSubmit = async (e) => {
    e.preventDefault()
    try {
      await saveConfig(config)
      setStatus({ type: "default", message: "Settings saved" })
    } catch (error) {
      setStatus({ type: "error", message: `Save failed: ${error}` })
    }
  }

  if (!config) {
    return <div className="flex-center min-h-full">{status?.message}</div>
  }

  return (
    <form onSubmit={handleSubmit} className="flex flex-col h-full overflow-hidden">
      <div className="flex-1 p-8 pl-10 overflow-y-scroll">
        <div className="flex flex-col gap-8 max-w-150 mx-auto">
          <SettingsItem
            title="FFmpeg"
            desc="Used to convert audio formats and shrink cover images. Make sure it is installed before downloading"
            className="gap-2"
          >
            {platform() === "windows" && (
              <>
                <Button
                  type="button"
                  onClick={handleDownloadFFmpeg}
                  disabled={ffmpegMessage !== null}
                  className="border-border hover:border-border"
                >
                  Download FFmpeg
                </Button>
                <Button
                  type="button"
                  onClick={handleDeleteFFmpeg}
                  disabled={ffmpegMessage !== null}
                  className="border-border hover:border-border"
                >
                  Delete FFmpeg
                </Button>
              </>
            )}
            <Button
              type="button"
              onClick={handleCheckVersion}
              disabled={ffmpegMessage !== null}
              className="border-border hover:border-border"
            >
              Check version
            </Button>
          </SettingsItem>

          <SettingsItem title="Download folder" desc="Where downloaded songs are saved">
            <Input
              value={config.download_path}
              onInput={(e) => handleChange("download_path", e.target.value)}
              placeholder="Choose a download folder"
            />
            <Button type="button" onClick={handleSelectFolder} className="border-l-0 border-border hover:border-border">
              Choose folder
            </Button>
          </SettingsItem>

          <SettingsItem title="Parallel downloads" desc="How many songs download at once. Higher is faster but uses more resources">
            <Select
              options={[
                { value: 1, label: "1" },
                { value: 2, label: "2" },
                { value: 3, label: "3 (recommended)" },
                { value: 4, label: "4" },
                { value: 5, label: "5" },
                { value: 6, label: "6" },
              ]}
              value={config.concurrent_downloads}
              onChange={(value) => handleChange("concurrent_downloads", value)}
            />
          </SettingsItem>

          <SettingsItem title="Instrumentals" desc="Also download instrumental versions (titles containing Instrumental)">
            <Select
              options={[
                { value: false, label: "Skip instrumentals" },
                { value: true, label: "Download instrumentals" },
              ]}
              value={config.download_instrumental}
              onChange={(value) => handleChange("download_instrumental", value)}
            />
          </SettingsItem>

          <SettingsItem title="Lyrics" desc="Download LRC lyrics from the Siren website">
            <Select
              options={[
                { value: false, label: "Skip lyrics" },
                { value: true, label: "Download lyrics" },
              ]}
              value={config.download_lyrics}
              onChange={(value) => handleChange("download_lyrics", value)}
            />
          </SettingsItem>

          <SettingsItem title="Date tag" desc="Date format written into the song metadata">
            <Select
              options={[
                { value: "year", label: "Year only: 2025" },
                { value: "full", label: "Full date: 2025-09-05" },
              ]}
              value={config.id3_date_format}
              onChange={(value) => handleChange("id3_date_format", value)}
            />
          </SettingsItem>

          <SettingsItem title="Album folder name" desc="Add a date prefix to album folder names">
            <Select
              options={[
                { value: "none", label: "Album name only: Album" },
                { value: "year", label: "Year prefix: [2025] Album" },
                { value: "lite", label: "Short date prefix: [250905] Album" },
                { value: "full", label: "Full date prefix: [2025-09-05] Album" },
              ]}
              value={config.custom_album}
              onChange={(value) => handleChange("custom_album", value)}
            />
          </SettingsItem>

          <SettingsItem title="Album covers" desc="Show cover images on the Home page. May slow the app down">
            <Select
              options={[
                { value: true, label: "Show covers" },
                { value: false, label: "Hide covers" },
              ]}
              value={config.show_cover}
              onChange={(value) => handleChange("show_cover", value)}
            />
          </SettingsItem>

          <SettingsItem title="Download status" className="gap-2">
            <Button
              type="button"
              onClick={() => handleSetAllDownloadStatus(true)}
              disabled={!songList?.length || isUpdatingDownloadStatus}
              className="border-border hover:border-border"
            >
              Mark all as downloaded
            </Button>
            <Button
              type="button"
              onClick={() => handleSetAllDownloadStatus(false)}
              disabled={!songList?.length || isUpdatingDownloadStatus}
              className="border-border hover:border-border"
            >
              Mark all as not downloaded
            </Button>
          </SettingsItem>

          {import.meta.env.DEV && (
            <SettingsItem title="Settings file">
              <Button type="button" onClick={handleOpenConfig} className="border-border hover:border-border">
                Open settings folder
              </Button>
            </SettingsItem>
          )}
        </div>
      </div>

      <div className="flex-center justify-end gap-4 mx-10 py-6 border-t">
        {(ffmpegMessage !== null || status) && (
          <span
            role="status"
            className={cn(
              "flex-1",
              ffmpegMessage === null && status?.type === "error" && "text-red-400",
              ffmpegMessage === null && status?.type === "warning" && "text-amber-400",
            )}
          >
            {ffmpegMessage ?? status?.message}
          </span>
        )}
        <Button type="button" onClick={handleReset}>
          Reset
        </Button>
        <Button type="submit">Save settings</Button>
      </div>
    </form>
  )
}
