Untagged single-track H.264 MP4 clips for the `media:upload` video programs,
made with ffmpeg 7 (lavfi colour source, libx264, `-movflags +faststart
-map_metadata -1 -fflags +bitexact`):

    ffmpeg -f lavfi -i color=c=red:s=WxH:d=SECONDS:r=FPS -c:v libx264 \
      -pix_fmt yuv420p -movflags +faststart -map_metadata -1 -fflags +bitexact WxH.mp4

64x48 (1 s, 5 fps), 320x240 (2.5 s, 10 fps), 160x90 (0.4 s, 25 fps),
48x64 (3 s, 1 fps).

The `-aac-` clips add an AAC audio track (`-c:a aac`, `-flags:a +bitexact`):
64x48-aac-mono (1 s, 10 fps, 64 kb/s) and 320x240-aac-stereo (2 s, 10 fps,
128 kb/s, 48 kHz).
