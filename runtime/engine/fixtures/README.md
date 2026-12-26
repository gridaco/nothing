# Engine regression tools

Shared media and authored test projects live in the [root fixtures directory](../../fixtures/README.md). This directory contains [playback workloads](playback/README.md) and [scrub report tools](scrub_report.py).

The playback workloads write projects in JSON, as they were before NCF. `nothing` stopped opening those with `0f9e99a9c`, so they need programs from before that commit.
