# Releasing N4

Record the version, hardware, build profile, SDKs, commands, and results for the artifacts you qualify. Use an Apple Silicon Mac with Metal for graphics and playback checks.

1. Review [Unreleased changes](CHANGELOG.md#unreleased), the [film format](format/spec/project-format.md), and [agent workflows](AGENT_READINESS.md).
2. Run the [contributor checks](CONTRIBUTING.md#check-your-work). Build the CLI with `just host-native` and validate the bundled films with `just examples-check sdk-free`. Use an [OpenUSD build](adapters/openusd/PROFILE.md#local-sdk-and-tests) to qualify Field Unit and the [Cycles bundle](adapters/cycles/README.md) to qualify path-traced Final.
3. For a macOS viewer bundle, follow the [packaging check](hosts/electron/README.md#what-to-run-when-changing-the-host). Open an example in the bundle and exercise playback and export.
