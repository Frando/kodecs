# [L] B-frames with lookahead

## Goal

kodecs-h264 encodes B-frames with spatial and temporal direct modes, choosing how
many to place between references from a lookahead of upcoming frames, and
supports weighted prediction for fades. BD-rate is reported against x264 at
matched settings.
