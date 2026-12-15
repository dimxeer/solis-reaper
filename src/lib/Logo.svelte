<script lang="ts">
  let { size = 18 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 107 109" aria-label="Solis Reaper" style="flex:none">
  <defs>
    <linearGradient id="sr-g" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="var(--rose-hi)" /><stop offset=".5" stop-color="var(--rose)" /><stop offset="1" stop-color="var(--rose-lo)" />
    </linearGradient>
  </defs>
  <path fill="url(#sr-g)" d="M51.11.04c72.27-2.42,75.02,105.84,4.57,108.79C-15.99,111.83-19.5,2.41,51.11.04ZM49.53,4.77C32.75,5.39,12.77,23.49,6.89,38.58c-8.83,22.67,4.37,35.01,26.62,25.81,16.76-6.93,36.61-29.34,32.53-48.72-1.48-7.04-9.68-11.16-16.51-10.91ZM82.91,41.39c-13.91,1.75-29.26,14.91-36.26,26.6-15.46,25.83-1.1,45.71,26.92,30.88,13.37-7.08,28.18-24.35,29.35-39.9.94-12.58-8.03-19.09-20-17.59Z" />
</svg>
