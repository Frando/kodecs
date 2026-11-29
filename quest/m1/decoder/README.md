# The decoder

## Goal

k264 decodes progressive 8-bit 4:2:0 H.264 up to High profile and passes the
conformance streams in scope, with the [root goal's](/quest/README.md) safety
proofs holding throughout. Its own work, once every child lands: settle the
public API, a `Decoder` that takes NAL units and returns frames or a typed
error. Then present the maintainer with whether moq-video should replace
OpenH264 with it (and move the repository to `moq-dev`), with benchmark
numbers.

## Plan

The [spike](/quest/m0/spike.md) records its verdict here: whether to
continue, and what to change about how the children are proved.
