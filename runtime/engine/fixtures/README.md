# Engine regression tools

Shared media and authored test projects live in the [root fixtures directory](../../fixtures/README.md). This directory contains [playback workloads](playback/README.md), [scrub report tools](scrub_report.py), and [session replay](session_replay.py).

The playback workloads and the session replay write projects in JSON, as they were before NCF. `nothing` stopped opening those with `0f9e99a9c`, so these tools need programs from before that commit.
