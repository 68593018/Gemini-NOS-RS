# RS-T7 统一验收矩阵

## 执行环境与判定

本地 Linux ARM64、Ubuntu 26.04.1、rustc 和 Cargo 1.101.0。代码基线 `42ded814f63862f20e80f4589f4d3b996e87322e`。[起点记录](evidence/RS-T7/start.log)在写入证据前采集。使用独立的 CARGO_TARGET_DIR 执行 [scripts/verify.sh](../../scripts/verify.sh)。[完整日志](evidence/RS-T7/verify.log)中未跟踪的 RS-T7 目录是本次证据。

|脚本步骤|本次结果|
|---|---|
|`cargo fmt --all -- --check`|通过|
|`cargo check --workspace --all-targets --locked`|通过|
|`cargo clippy --workspace --all-targets --locked -- -D warnings`|通过|
|`cargo test --workspace --locked`|通过，11 单元、47 集成、18 文档，共 76 项|
|`cargo test --workspace --doc --locked`|通过，4 运行示例与 14 编译失败反例，已计入上项|
|`cargo build --workspace --release --locked`|通过，[库产物](evidence/RS-T7/release.log)|
|`cargo doc --workspace --no-deps --locked`|通过，[文档索引](evidence/RS-T7/rustdoc.log)|

补充执行[全特性全目标 Clippy](evidence/RS-T7/clippy-all.log)，覆盖需要 bench-metrics 的示例。架构文档的示例首次手工调用 rustc 时未定位到传递依赖，随后把同一示例置于基线临时副本的 examples 中，以 Cargo Release 构建运行通过，见[两次记录](evidence/RS-T7/example.log)。不计入 76 项。

## V1～V25

下表的测试名可在本次完整日志中检索。V1、V23～V25 含工程审核或历史校验，不按额外单测计数。V21、V22 是本次原生 GitHub 作业，均执行仓库的七步脚本。

|编号|验收内容|结果|主要依据|
|---|---|---|---|
|V1|工程结构与版本|通过|[Git 记录](evidence/RS-T7/start.log)、[工作区](evidence/RS-T7/workspace.log)、version_includes_cargo_release_components|
|V2|强类型 Table|通过|Table 五项 compile_fail、independent_models_and_instances、conditional_writes_preserve_original_on_failure|
|V3|存储后端抽象|通过|interchangeable_storage_without_hash_or_default，测试后端无需 Hash 或 Default|
|V4|所有权与生命周期|通过|non_clone_entry_is_borrowed_in_place、drop_follows_ownership、last_handle_releases_each_table_independently|
|V5|读写权限隔离|通过|ReadHandle、WriteHandle 和回调借用的编译反例，禁止越权、复制写者、移后使用与引用逃逸|
|V6|并发多读者|通过|simultaneous_readers_and_independent_tables、three_readers_check_every_one_of_100000_entries|
|V7|状态订阅及版本|通过|successful_and_rejected_writes_have_exact_versions、version_wrap_requires_full_sync、independent_versions_and_close_after_drain_or_resync|
|V8|初始同步|通过|registration_gap_and_sync_races_preserve_final_state，覆盖注册空窗及扫描竞争|
|V9|增量合并|通过|repeated_cycles_keep_first_key_and_last_delete_and_detect_a_new_tail、owned_key_one_hash_and_no_duplicate_replacement|
|V10|独立消费|通过|independent_tokio_consumers_and_slow_overflow、newer_window_does_not_prove_absence_in_an_older_window|
|V11|溢出与恢复|通过|overflow_is_local_sticky_and_recoverable、full_slot_duplicate_new_key_and_recovery|
|V12|异步通知与取消|通过|cancel_before_and_after_wakeup_then_wait_again、tokio_waiter_wakes_to_overflow_not_an_event_count|
|V13|批量写入|通过|mixed_results_borrow_non_clone_and_scan、million_exact_values、locks_registration_notifications_and_mid_batch_wrap|
|V14|并发一致性|通过|readers_registration_and_resync_during_batch、resync_holding_read_lock_then_batch_wakes_after_unlock|
|V15|异常与资源释放|通过|panic_wakes_waiter_and_drops_unexecuted_inputs、write_panic_poisons_only_its_table、dropped_subscribers_release_pending_keys_and_registry_entries|
|V16|配置事务与校验|通过|validation_and_conflict_leave_running_and_watch_unchanged、publication_during_validation_rejects_stale_candidate、concurrent_readers_only_see_complete_revisions|
|V17|提交、取消与回退|通过|initial_candidate_cancel_commit_and_foreign_identity、rollback_revalidates_before_publishing，取消通过丢弃事务实现|
|V18|保存与恢复|通过|startup_default_save_commit_rollback_and_restart、every_save_stage_and_directory_uncertainty、overlapping_saves_choose_snapshot_under_save_lock、损坏和异常退出测试|
|V19|配置通知|通过|latest_cancel_rollback_close_and_release、closing_wakes_already_waiting_consumer|
|V20|配置驱动业务状态|通过|successful_commit_precedes_business_and_public_state，提交、计算、状态读取与关闭均断言|
|V21|ARM64 完整回归|通过|[ubuntu-24.04-arm](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52322997639/job/161822216004)|
|V22|x86_64 完整回归|通过|[ubuntu-24.04](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52322997639/job/161822216384)|
|V23|性能基线追溯|通过|[隔离复核日志](evidence/RS-T7/performance-check.log)，保留 T6.3 原裁决，未重跑负载|
|V24|架构与依赖|通过|[设计审核](RS-T7-architecture-review.md)、[规模与依赖](RS-T7-code-inventory.md)，核对实际代码、特性和依赖树|
|V25|代码、文档及 GitHub 交付|通过|[基线文件树](evidence/RS-T7/baseline-tree.log)、[提交历史](evidence/RS-T7/commits.log)、[本次双架构结果](evidence/RS-T7/ci.json)，验收代码与远端一致|

[Verify 运行 52322997639](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52322997639) 对应 `c8c1c51827e971e5472c26c7ed20a1d2f0084bd9`，包含本次回归原始证据与清单。最终报告归档另触发 Verify，按归档 SHA 在 [main 记录](https://github.com/68593018/Gemini-NOS-RS/actions/workflows/verify.yml?query=branch%3Amain) 核对。此矩阵不把历史压力数据视为本轮执行。
