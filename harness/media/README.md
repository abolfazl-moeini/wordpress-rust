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

The `-tail` clips keep ffmpeg's default layout (moov after mdat, no
faststart; same flags otherwise plus `-flags:v +bitexact`): 64x48-tail (1 s,
5 fps, red) and 96x64-tail (2 s, 10 fps, blue).

The `-rot90` and `-rot180` clips are 64x48 copies with a rotated tkhd matrix
(`ffmpeg -display_rotation N -i 64x48.mp4 -c copy -map_metadata -1 -flags:v
+bitexact -fflags +bitexact`); `64x48-portrait` is `-rot90` with the tkhd
width and height swapped to 48x64 as phones write them (the sample entry still
says 64x48).

The tagged clips keep ffmpeg's `-metadata` items (moov `udta`/`meta`/`ilst`):
64x48-lavf (1 s, 5 fps, only the default encoder tag), 64x48-tags (title and
artist added), 96x64-tail-tags (2 s, 10 fps, no faststart, title and genre)
and 64x48-aac-tags (1 s, mono AAC at 64 kb/s, title, artist, comment, date).
