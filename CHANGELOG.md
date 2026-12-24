# Changelog

All notable changes to pinstar are documented in this file.

## [1.1.8] - 2026-12-24

### Added

- Add copy, paste, and duplicate for canvas elements

### Miscellaneous

- Bump lru from 0.19.0 to 0.19.2
- Bump ratatui-textarea from 0.9.4 to 0.9.5
## [1.1.7] - 2026-12-23

### Added

- Own validated saved-data edits and semantic history

### Fixed

- Refresh serde and affected transitive dependencies

### Miscellaneous

- Integrate Pinstar 1.1.6 before releasing Canvas edits

### Release

- V1.1.7
## [1.1.6] - 2026-11-21

### Fixed

- Use the maintained Mermaid parser release

### Miscellaneous

- Bump uuid from 1.29.0 to 1.29.2
- Bump ratatui-textarea from 0.9.3 to 0.9.4

### Release

- V1.1.6
## [1.1.5] - 2026-11-02

### Added

- Render native Mermaid state transitions and notes
- Render native Mermaid sequence diagrams
- Render native Mermaid entity relationships

### CI

- Follow the published clin codec baseline

### Documentation

- Describe native diagram support and limits

### Fixed

- Preserve host-owned rename popup hints
- Fit flowchart groups without obscuring labels
- Pin quoted-subgraph parser correction
- Read source through the locked file handle
- Reject reserved statements that cannot round-trip
- Clip canvas edges before braille sampling
- Coordinate writers and retain edits made after save failures
- Retain unmodeled titles and compare drafts without allocations
- Match raw editor hit testing to rendered bounds
- Retain source metadata across undo and redo
- Surface persistence errors and require explicit discard
- Bound decode requests and resolve canvas attachments
- Reject lossy imports and round-trip supported syntax
- Bound offscreen edges and use native text coordinates
- Retain source drafts and snapshot text before editing
- Reject stale writes and preserve untouched canvas data
- Preserve file permissions and symlink targets

### Miscellaneous

- Bump uuid from 1.28.0 to 1.29.0
- Merge main and preserve image regression tests
- Bump lru from 0.18.5 to 0.19.0

### Testing

- Cover schema sizes and UTF-8 safety

### Release

- V1.1.5
## [1.1.4] - 2026-10-23

### Added

- Allow hosts to select codecs (#35)
- Allow hosts to select image codecs

### CI

- Check codec selection against paired clin revision

### Release

- V1.1.4
## [1.1.3] - 2026-10-21

### CI

- Release Linux archives and installation instructions (#33)
- Pin validated Clin main
- Pin the final portable Clin consumer
- Include Clin native Canvas identity fixes
- Test the published-dependency Clin consumer

### Release

- V1.1.3
## [1.1.2] - 2026-10-21

### Added

- Let embedding hosts guard Canvas saves and retain failures

### CI

- Report verified release CI to branch protection
- Adopt identified crates.io publication checks
- Adopt verified packaged policy discovery
- Include Unicode-safe consumer compatibility checks
- Check Clin adapters against library candidates

### Documentation

- Align registry embedding and release credentials with maintained workflows

### Fixed

- Use release archive verification proven with current Cargo
- Carry maintained Mermaid backend to registry consumers

### Miscellaneous

- Bump yaml-rust2 from 0.10.4 to 0.13.0
- Bump uuid from 1.26.1 to 1.28.0
- Bump image from 0.25.9 to 0.25.10
- Bump merman-core from 0.6.0 to 0.9.0

### Release

- V1.1.2
## [1.1.1] - 2026-10-19

### Release

- V1.1.1
## [1.1.0] - 2026-10-19

### Added

- Add bounded read-only Mermaid flowchart previews
- Allow disabling internal hints via Settings
- Align right-click marquee style with graf

### Fixed

- Tokenize YAML safely and bound raw parser work
- Bound Mermaid expansion before semantic parsing
- Inherit host colors in embedded diagram rows
- Preserve local directions and sanitize shape labels
- Retain complete subgraph titles in terminal previews
- Preserve grapheme clusters in Mermaid labels
- Added show_hints field to Settings initializer

### Miscellaneous

- Bump lru from 0.18.4 to 0.18.5
- Bump ratatui-image from 11.0.8 to 11.1.0
- Version bump
- Version bump
- Bump uuid from 1.26.0 to 1.26.1
- Added API.md and updated README.md
- Updated README.md

### Styling

- Cargo fmt

### Build

- Lock non-expanding YAML scanner dependencies
- Audit Mermaid parser dependency licenses

### Release

- V1.1.0
## [1.0.0] - 2026-09-06

### CI

- Fixed release workflow smoke test
- False positive deny checks fixed
- Small behaviour fixes

### Fixed

- Fixed images not rendering

### Styling

- Cargo fmt

### Release

- V1.0.0
- V1.0.0
- V1.0.0
## [0.6.0] - 2026-09-05

### Added

- Extract lib API for host embedding (clin-rs canvas view)

### CI

- Fix permissions for ci workflow
- Use central workflows from .github repo
- General ci fixes for migration
- Routed all ci/cd channels to the central repo

### Fixed

- Marquee drag threshold is strict Manhattan distance (clin parity)

### Miscellaneous

- Add beta labeler workflow caller

### Styling

- Cargo fmt
## [0.5.0] - 2026-05-22

### Fixed

- Fixed footer hints, small EXT fixes
- Fixed footer hints, small EXT fixes

### Miscellaneous

- Update readme and help pages
- Update readme and help pages

### Add

- More QOL for flowcharts
## [0.3.3] - 2026-05-12

### Fixed

- Fixed footer hints, small EXT fixes
## [0.3.2] - 2026-05-12

