<script lang="ts" module>
  // Lucide icons (same set as helacap), one name per meaning across the app.
  import * as L from "@lucide/svelte";
  const MAP: Record<string, any> = {
    download: L.ArrowDownToLine, queue: L.ListVideo, library: L.FolderOpen, settings: L.Settings2,
    paste: L.ClipboardPaste, search: L.Search, video: L.Clapperboard, audio: L.AudioLines, image: L.Image,
    folder: L.Folder, open: L.ExternalLink, x: L.X, retry: L.RotateCw, trash: L.Trash2, check: L.Check,
    alert: L.CircleAlert, minus: L.Minus, square: L.Square, mini: L.PictureInPicture2, expand: L.Maximize2,
    list: L.List, link: L.Link2, bolt: L.Zap, loader: L.LoaderCircle, cookie: L.Cookie, spark: L.Sparkles,
    pause: L.Pause, home: L.House, scissors: L.Scissors, captions: L.Captions, compress: L.Shrink,
    convert: L.FileAudio, music: L.Music2, user: L.User, arrow: L.ArrowUpRight, plus: L.Plus, file: L.FileVideo,
    chevron: L.ChevronDown, tools: L.WandSparkles, drop: L.Upload,
  };
</script>

<script lang="ts">
  let { name, size = 18, stroke = 1.75 }: { name: string; size?: number; stroke?: number } = $props();
  const C = $derived(MAP[name] ?? L.Circle);
</script>

<C {size} strokeWidth={stroke} aria-hidden="true" />
