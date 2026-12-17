import { confirm, message } from "@tauri-apps/plugin-dialog"
import { openUrl } from "@tauri-apps/plugin-opener"
import { useEffect, useMemo, useRef, useState } from "react"
import { VirtuosoGrid } from "react-virtuoso"
import { Button } from "@/components/button"
import { MusicItem } from "@/components/music"
import { Tab } from "@/components/tab"
import { cn } from "@/utils/cn"
import { getConfig } from "@/utils/config"
import { useAppStore } from "@/utils/store"

export function HomePage() {
  const { hasUpdate, songList, years, status, loading, isDownloading, refreshSongList, downloadSongs } = useAppStore()
  const [selectedYear, setSelectedYear] = useState("all")
  const [selectedFilter, setSelectedFilter] = useState("all")
  const [showCover, setShowCover] = useState(true)
  const [selectedSongIds, setSelectedSongIds] = useState([])
  const [isConfirmingDownload, setIsConfirmingDownload] = useState(false)
  const selectionAnchor = useRef(null)

  // 是否显示封面
  useEffect(() => {
    getConfig().then((config) => setShowCover(config.show_cover))
  }, [])

  useEffect(() => {
    if (!songList?.length) {
      setSelectedSongIds([])
      return
    }

    const availableSongIds = new Set(songList.map((song) => song.id))
    setSelectedSongIds((current) => current.filter((songId) => availableSongIds.has(songId)))
  }, [songList])

  // 缓存过滤后的歌曲列表
  const filteredSongs = useMemo(() => {
    const albumMap = (songList || []).reduce((map, song) => {
      const { publish, download, album_id = "" } = song

      if (
        (selectedYear !== "all" && !publish?.startsWith(selectedYear)) ||
        (selectedFilter === "pending" && download) ||
        (selectedFilter === "downloaded" && !download)
      ) {
        return map
      }

      const list = map.get(album_id) || []
      list.push(song)
      map.set(album_id, list)
      return map
    }, new Map())

    // 专辑层面倒序显示，歌曲顺序保持正序不变
    return [...albumMap.values()].reverse().flat()
  }, [songList, selectedYear, selectedFilter])

  const selectedSongIdSet = useMemo(() => new Set(selectedSongIds), [selectedSongIds])
  const selectedSongs = useMemo(
    () => (songList || []).filter((song) => selectedSongIdSet.has(song.id)),
    [songList, selectedSongIdSet],
  )

  const handleSongSelection = (songId, event) => {
    if (loading || isDownloading) return

    if (event.shiftKey) {
      const anchorIndex = filteredSongs.findIndex((song) => song.id === selectionAnchor.current)
      const songIndex = filteredSongs.findIndex((song) => song.id === songId)
      if (anchorIndex !== -1 && songIndex !== -1) {
        const range = filteredSongs
          .slice(Math.min(anchorIndex, songIndex), Math.max(anchorIndex, songIndex) + 1)
          .map((song) => song.id)
        setSelectedSongIds((current) => (event.ctrlKey || event.metaKey ? [...new Set([...current, ...range])] : range))
        return
      }
    }

    selectionAnchor.current = songId
    setSelectedSongIds((current) => {
      if (!event.ctrlKey && !event.metaKey) return [songId]
      return current.includes(songId) ? current.filter((id) => id !== songId) : [...current, songId]
    })
  }

  const handleDownload = async (targets) => {
    setIsConfirmingDownload(true)
    try {
      let songs = targets
      if (!songs) {
        const config = await getConfig()
        songs = (songList || []).filter(
          (song) => !song.download && (config.download_instrumental || !song.instrumental),
        )
      }

      if (songs.length === 0) {
        return await message("There are no songs to download right now.", { title: "Download songs", okLabel: "OK" })
      }

      if (
        (!targets || songs.length > 1) &&
        !(await confirm(`This will download ${songs.length} songs. Continue?`, {
          title: "Download songs",
          kind: "warning",
          okLabel: "Download",
          cancelLabel: "Cancel",
        }))
      )
        return

      const result = await downloadSongs(targets)
      if (targets && result?.successSongIds?.length) {
        const successSongIds = new Set(result.successSongIds)
        setSelectedSongIds((current) => current.filter((songId) => !successSongIds.has(songId)))
      }
    } catch (error) {
      console.error("下载失败:", error)
    } finally {
      setIsConfirmingDownload(false)
    }
  }

  if (!songList) {
    return (
      <div className="flex-center flex-col gap-2 h-full">
        <h2 className="text-2xl">No data yet</h2>
        <span className="text-secondary pb-6">{status?.message}</span>
        <Button onClick={refreshSongList} disabled={loading}>
          Get song list
        </Button>
      </div>
    )
  }

  return (
    <div className="flex flex-col h-full overflow-hidden">
      <div className="flex-center justify-between mx-10 px-6 py-5 border border-t-0 backdrop-blur-2xs">
        <Tab
          items={[{ value: "all", label: "All years" }, ...years.map((year) => ({ value: year, label: year }))]}
          value={selectedYear}
          onChange={setSelectedYear}
        />
        <Tab
          items={[
            { value: "all", label: "All songs" },
            { value: "pending", label: "Not downloaded" },
            { value: "downloaded", label: "Downloaded" },
          ]}
          value={selectedFilter}
          onChange={setSelectedFilter}
        />
      </div>

      <VirtuosoGrid
        totalCount={filteredSongs.length}
        listClassName="grid grid-cols-[repeat(auto-fit,minmax(460px,1fr))] gap-2 my-2 pl-10 pr-8"
        style={{ overflowY: "scroll" }}
        itemContent={(index) => (
          <MusicItem
            song={filteredSongs[index]}
            showCover={showCover}
            selected={selectedSongIdSet.has(filteredSongs[index].id)}
            onSelect={handleSongSelection}
          />
        )}
      />

      <div className="flex-center justify-end gap-4 mx-10 py-6 border-t">
        {status && (
          <span
            className={cn(
              "flex-1 min-w-0 truncate",
              status?.type === "error" && "text-red-400",
              status?.type === "warning" && "text-amber-400",
            )}
          >
            {status.message}
          </span>
        )}
        {hasUpdate && (
          <Button
            onClick={() => openUrl("https://github.com/nuthx/siren-downloader/releases/latest")}
            className="text-amber-400 border-amber-400/80 hover:text-amber-400/70 hover:border-amber-400/50"
          >
            New version available
          </Button>
        )}
        <Button onClick={refreshSongList} disabled={loading}>
          Refresh song list
        </Button>
        <Button
          onClick={() => handleDownload(selectedSongs)}
          disabled={loading || isDownloading || isConfirmingDownload || selectedSongIds.length === 0}
        >
          Download selected{selectedSongIds.length > 0 && ` (${selectedSongIds.length})`}
        </Button>
        <Button onClick={() => handleDownload()} disabled={loading || isDownloading || isConfirmingDownload}>
          Download all
        </Button>
      </div>
    </div>
  )
}
