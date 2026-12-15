import type { ToolId } from "./state.svelte";

export interface ToolDef {
  id: ToolId;
  title: string;
  sub: string;
  icon: string;
  input: "link" | "file";
  tint: string;
}

/** The everyday tools shown on Home. */
export const TOOLS: ToolDef[] = [
  { id: "audio", title: "Link to MP3", sub: "Just the sound, with cover art", icon: "music", input: "link", tint: "#ff3b7a" },
  { id: "clip", title: "Cut a clip", sub: "Only the part you need", icon: "scissors", input: "link", tint: "#ff9f43" },
  { id: "thumbnail", title: "Get thumbnail", sub: "Full-size cover image", icon: "image", input: "link", tint: "#7cb8ff" },
  { id: "subtitles", title: "Get subtitles", sub: "Save captions as .srt", icon: "captions", input: "link", tint: "#b18cff" },
  { id: "compress", title: "Shrink video", sub: "Fit WhatsApp or Discord", icon: "compress", input: "file", tint: "#5fe3a1" },
  { id: "to_mp3", title: "Video to MP3", sub: "From a file on your PC", icon: "convert", input: "file", tint: "#ffd166" },
  { id: "to_mp4", title: "Make it MP4", sub: "Plays on every device", icon: "video", input: "file", tint: "#4dd6e0" },
];
