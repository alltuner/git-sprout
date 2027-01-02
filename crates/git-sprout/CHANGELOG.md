# Changelog

## [0.1.12](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.11...git-sprout-v0.1.12) (2027-01-02)


### Bug Fixes

* leave paths to git when a filter driver is named unset or unspecified ([#93](https://github.com/alltuner/git-sprout/issues/93)) ([0b92320](https://github.com/alltuner/git-sprout/commit/0b923207717da9cf1fd932d0223eab7bca5ad7fd))
* read a literal text=unset the way git does ([#37](https://github.com/alltuner/git-sprout/issues/37)) ([07fbbb0](https://github.com/alltuner/git-sprout/commit/07fbbb018f7db27302944a091e5861255f299d9b))

## [0.1.11](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.10...git-sprout-v0.1.11) (2026-12-30)


### Bug Fixes

* shim status and install ignore the exec path git puts first on PATH ([#90](https://github.com/alltuner/git-sprout/issues/90)) ([c356eb5](https://github.com/alltuner/git-sprout/commit/c356eb5ed26620c93cc1b51e80a21b10ea913c09))

## [0.1.10](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.9...git-sprout-v0.1.10) (2026-12-30)


### Features

* a git shim on PATH that sends worktree add to git-sprout ([#85](https://github.com/alltuner/git-sprout/issues/85)) ([d38ac05](https://github.com/alltuner/git-sprout/commit/d38ac05f8552dd9eea76953694d0fd87d0582329))
* ship the git shim in the Homebrew formula, opt-in by PATH ([#87](https://github.com/alltuner/git-sprout/issues/87)) ([25312c6](https://github.com/alltuner/git-sprout/commit/25312c6a5c63b61be7c308cd5139afce4ea8f4b9))


### Bug Fixes

* never reset the source checkout when GIT_DIR names it ([#88](https://github.com/alltuner/git-sprout/issues/88)) ([282fb81](https://github.com/alltuner/git-sprout/commit/282fb816745342c7d6aed20ba73e4e8b03f0f140))

## [0.1.9](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.8...git-sprout-v0.1.9) (2026-12-29)


### Bug Fixes

* apply the checkout umask to emulated symlinks ([#73](https://github.com/alltuner/git-sprout/issues/73)) ([8bb8feb](https://github.com/alltuner/git-sprout/commit/8bb8feb56bc0d05e5a13954ce8193254ace8ee92))
* read checkout attributes from the target during concurrent edits ([#74](https://github.com/alltuner/git-sprout/issues/74)) ([6da62cf](https://github.com/alltuner/git-sprout/commit/6da62cf58bad28e63814323bceabf5abf1a5dd65))

## [0.1.8](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.7...git-sprout-v0.1.8) (2026-12-24)


### Miscellaneous Chores

* release 0.1.8 ([#64](https://github.com/alltuner/git-sprout/issues/64)) ([08bc2e8](https://github.com/alltuner/git-sprout/commit/08bc2e8f7cfd1cdc18ad59bab3eb9004ca5f2e81))

## [0.1.7](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.6...git-sprout-v0.1.7) (2026-12-14)


### Documentation Updates

* rebuild the site on the All Tuner docs kit ([#48](https://github.com/alltuner/git-sprout/issues/48)) ([31abf1d](https://github.com/alltuner/git-sprout/commit/31abf1dfcaba9b9755977615346422c049174313))

## [0.1.6](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.5...git-sprout-v0.1.6) (2026-12-14)


### Bug Fixes

* check the source's attributes files against the blobs a checkout reads ([#38](https://github.com/alltuner/git-sprout/issues/38)) ([91b4027](https://github.com/alltuner/git-sprout/commit/91b4027c92408dd30ae7a48b3925b568ba9b2db2))
* compare the attribute sources each worktree reads ([#36](https://github.com/alltuner/git-sprout/issues/36)) ([e839d0a](https://github.com/alltuner/git-sprout/commit/e839d0a39d144dbeb10fbbf73b60bd03f138a943))
* read feature.manyFiles and core.splitIndex the way git does ([#41](https://github.com/alltuner/git-sprout/issues/41)) ([45eeab9](https://github.com/alltuner/git-sprout/commit/45eeab912707d708ba237c21d0546fce83123bd6))


### Documentation Updates

* use the carved tool logo from brand.alltuner.com ([#45](https://github.com/alltuner/git-sprout/issues/45)) ([e8c366f](https://github.com/alltuner/git-sprout/commit/e8c366fb82467172dce3ea1a57d12f3f64194728))

## [0.1.5](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.4...git-sprout-v0.1.5) (2026-11-24)


### Bug Fixes

* **deps:** update gix-index to 0.59, gix-hash to 0.29 and gix-error to 0.5.3 ([#39](https://github.com/alltuner/git-sprout/issues/39)) ([f1d259d](https://github.com/alltuner/git-sprout/commit/f1d259d46401db9a6960933232871df1ef3352d7))
* read line-ending settings the way git does ([#29](https://github.com/alltuner/git-sprout/issues/29)) ([48a196b](https://github.com/alltuner/git-sprout/commit/48a196bf35900763b0cc397bec21192d651c3515))

## [0.1.4](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.3...git-sprout-v0.1.4) (2026-11-21)


### Bug Fixes

* leave a working copy that no longer matches its blob size to git ([#32](https://github.com/alltuner/git-sprout/issues/32)) ([d68ed33](https://github.com/alltuner/git-sprout/commit/d68ed339f83afed64f5401244e958b029fed0161))

## [0.1.3](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.2...git-sprout-v0.1.3) (2026-11-17)


### Bug Fixes

* **deps:** update gix-hash to 0.28 and gix-index to 0.58 together ([#26](https://github.com/alltuner/git-sprout/issues/26)) ([ca14e8d](https://github.com/alltuner/git-sprout/commit/ca14e8db8a98d21b4adfc6508dd0490ff85eb75f))


### Documentation Updates

* mark the git shim as planned ([#27](https://github.com/alltuner/git-sprout/issues/27)) ([b44b355](https://github.com/alltuner/git-sprout/commit/b44b355b24b75a3b25d7a109fbdbdc652a638ed2))

## [0.1.2](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.1...git-sprout-v0.1.2) (2026-11-17)


### Bug Fixes

* resolve the requested worktree destination during concurrent creation ([#22](https://github.com/alltuner/git-sprout/issues/22)) ([71142aa](https://github.com/alltuner/git-sprout/commit/71142aac852971346819503ed20020b5e58c4402))


### Miscellaneous Chores

* **deps:** update rust crate filetime to v0.2.30 ([#25](https://github.com/alltuner/git-sprout/issues/25)) ([891eab1](https://github.com/alltuner/git-sprout/commit/891eab19fe16c3f5ce6f2dfd8c9e80a93d4ecd33))


### Documentation Updates

* link the sponsor page by its trailing-slash URL ([#18](https://github.com/alltuner/git-sprout/issues/18)) ([d2c0bbe](https://github.com/alltuner/git-sprout/commit/d2c0bbee71faac98d5bf7b5a2e3dfb830aafed08))

## [0.1.1](https://github.com/alltuner/git-sprout/compare/git-sprout-v0.1.0...git-sprout-v0.1.1) (2026-09-07)


### Bug Fixes

* **deps:** update rust crate gix-index to 0.55.0 ([#8](https://github.com/alltuner/git-sprout/issues/8)) ([30e088e](https://github.com/alltuner/git-sprout/commit/30e088e12df9d386b8ef4e44c6268a226902c541))
* resolve the current checkout the way the worktree listing is ([#12](https://github.com/alltuner/git-sprout/issues/12)) ([11d1b75](https://github.com/alltuner/git-sprout/commit/11d1b754bc7d2cc202c454eb3f73c0a63d20806b))
* use absorbed submodule checkout as source ([#9](https://github.com/alltuner/git-sprout/issues/9)) ([13cfaa3](https://github.com/alltuner/git-sprout/commit/13cfaa3138fe65214d73ee4fa71d7bbc3101a2e1))


### Documentation Updates

* give the package indexes a real page instead of a stub ([#11](https://github.com/alltuner/git-sprout/issues/11)) ([54cc0f9](https://github.com/alltuner/git-sprout/commit/54cc0f9e02cb62d7d3f3a42c7d0cb9cec7dc3b74))

## 0.1.0 (2026-08-20)


### Features

* materialise the new worktree with block clones ([0da8c3a](https://github.com/alltuner/git-sprout/commit/0da8c3af6081b170522be61558f1af9507a2e331))
* parse the git worktree add surface and delegate everything ([e6e28c1](https://github.com/alltuner/git-sprout/commit/e6e28c1f8a5636be1f16affde127e776430cbb9b))
* report how many subtrees were cloned in one call ([a9fef63](https://github.com/alltuner/git-sprout/commit/a9fef6322182a343b242d275c427964c9570b170))
* scaffold the git-sprout workspace and release pipeline ([bd4ae0f](https://github.com/alltuner/git-sprout/commit/bd4ae0f6c6723c6eeab55165d40e82a0133ab3f1))
* the tool — argument parsing, block cloning and index-based verification ([5345014](https://github.com/alltuner/git-sprout/commit/5345014daefd95d8e5ca76d219a500c2f35baf53))


### Bug Fixes

* build and test on linux and windows as well as macos ([52ddf14](https://github.com/alltuner/git-sprout/commit/52ddf14431ab3f1bb4996a50a39848d93a8fe683))
* delegate on an unborn HEAD and give clones a checkout's permissions ([21199b4](https://github.com/alltuner/git-sprout/commit/21199b4fa2b14023d458f25d947911fa05c8c4d0))
* fold collision groups over the source's paths as well as the target's ([a6de732](https://github.com/alltuner/git-sprout/commit/a6de7325c347b5aa898ed71567490e02074cda7b))
* keep the index version the repository asked for ([fe3cb22](https://github.com/alltuner/git-sprout/commit/fe3cb220b152357b790c8790c60a3a5561f22339))
* leave a split-index repository to git ([d942b77](https://github.com/alltuner/git-sprout/commit/d942b7727bf7457078298c1140986142eb4d95a7))
* settle case collisions like git, and survive an interrupt ([f4d7553](https://github.com/alltuner/git-sprout/commit/f4d75535ef4193fcc62370e12243908dd3e6f8e8))
* stop deadlocking against git on large path lists ([49d5767](https://github.com/alltuner/git-sprout/commit/49d57671bc5696548afea5e23995f6016fcb7b16))


### Documentation Updates

* record where the build spec's verification rule is unsound ([93c1c1a](https://github.com/alltuner/git-sprout/commit/93c1c1a6c211ce42608571f4e20c9d5ae5879301))


### Styling Changes

* satisfy clippy on the collision regression test ([02dff94](https://github.com/alltuner/git-sprout/commit/02dff945b99a8e9194760f0352321fcb87717799))
