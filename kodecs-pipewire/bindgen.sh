#!/usr/bin/env bash
# Regenerate with bindgen 0.72.1 and PipeWire 1.6.11 headers.
set -euo pipefail
cd "$(dirname "$0")"
bindgen --no-prepend-enum-name --no-doc-comments --no-layout-tests --with-derive-eq \
  --no-partialeq 'spa_(hook|source|loop_utils_methods)' \
  --blocklist-item 'SPA_TYPE_INFO_.*|SPA_AUDIO_FORMAT_(S|U|F)(16|18|20|24|24_32|32|64)(_OE)?' \
  --blocklist-type timespec --raw-line 'pub use libc::timespec;'  \
  --allowlist-type 'spa_(io_clock|io_type|pod(|_object|_prop|_choice|_parser|_builder)|callbacks|interface|hook_list|loop_utils_methods|dict|hook|meta(|_type|_cursor|_region|_bitmap|_header|_videotransform)|data|buffer|chunk|audio_(info_raw|channel|format)|video_(flags|info|format|color_.*|transfer_function)|media_type|media_subtype|format|param_(type|buffers)|direction|data_type|choice_type)' \
  --allowlist-var 'SPA_(ASYNC_.*|DICT_FLAG_.*|TYPE_.*|POD_PROP_FLAG_.*|META_.*|VIDEO_FLAG_.*|AUDIO_MAX_CHANNELS|CHOICE_.*|TYPE_OBJECT_.*)' \
  --blocklist-function '.*' --generate types,vars -o src/spa/sys.rs wrapper.h -- -I"${1:?pass the spa-0.2 include directory}"
