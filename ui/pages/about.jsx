import { openUrl } from "@tauri-apps/plugin-opener"
import packageJson from "#/package.json"

export function AboutPage() {
  return (
    <div className="flex-center flex-col gap-16 h-full">
      <div className="flex-center flex-col gap-2">
        <img src="/logo/siren.svg" alt="logo" className="w-54" />
        <h1 className="text-xl font-bold">Arknights Monster Siren Downloader</h1>
        <span className="text-secondary pt-1">Version {packageJson.version}</span>
      </div>

      <button type="button" onClick={() => openUrl("https://github.com/nuthx/siren-downloader")}>
        <img
          src="/logo/github.svg"
          alt="logo"
          className="size-6 hover:opacity-70 cursor-pointer transition"
          draggable="false"
        />
      </button>

      <div className="flex-center flex-col gap-1 text-xs text-secondary text-center">
        <p>This tool is for learning and technical exchange only. All music copyrights belong to the original authors and rights holders. Downloaded content must not be used commercially.</p>
        <p>The Monster Siren Records name and logos used in this tool are trademarks or copyrighted marks of their rightful owners, used for identification only.</p>
      </div>
    </div>
  )
}
