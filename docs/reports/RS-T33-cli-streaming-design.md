# RS-T33 CLI 传输与会话

声明式匹配继续区分带前缀和不带前缀的 Show、Fib。只有无参数全表分支调用业务 page。管理层仅传递类型推导出的键，业务自行读取、检查状态并格式化。其余命令保留一次执行和单帧输出。

|阶段|线格式及行为|
|---|---|
|请求|原 4 字节大端长度及 JSON，id 和 command 不变|
|开始及数据|首个同 id 的成功响应即开始，输出含唯一表头。more=true 要求同 id 下一帧，帧之间由客户端补换行。成功续帧不得为空或 close|
|完成|more 缺省为 false，编码时省略。终帧可含最后一批，也可为空。普通命令只有这一帧。query_ns 累计业务读取，execute_ns 包括此前各批写等待，均不含最后一次网络写|
|业务失败|以 ok=false、error 和原 id 结束。已显示部分不撤回，非交互命令失败退出，连接仍可处理下一请求|
|断开与损坏|写失败或单帧写超时 5 秒直接结束会话，不向残帧后追加错误。客户端逐帧限时 10 秒，拒绝 id 变化、非法续帧或缺终帧。管道关闭导致客户端退出并关闭连接|
|停止|沿用原有会话回收。每页发送成功后 yield，停止或写失败会丢弃当前请求局部值|

客户端和服务端应配套升级。新版客户端可读取旧单帧。旧版忽略 more 的原始客户端可能把首批误判为全部结果。测试库 perf_uds.receive 为旧断言组合文本，生产客户端逐帧刷新。终端、SSH 外层或管道下游仍可自行缓冲。无额外翻页命令，取消通过关闭连接实现。内核 socket 已接受的有限数据不能收回，断开到下次失败写之间可能发生少量预读。

## 完整流式输出函数

以下摘录来自 [session.rs](../../crates/syscomp/management/src/session.rs)。业务调用见 [分发处](../../crates/syscomp/management/src/cli/mod.rs) 及 [Route 页面](../../crates/router/route/src/cli.rs)。函数直接发送续帧，返回最后一批给同文件 Session::serve 的普通应答路径。

```rust
impl Frames<'_> {
    pub async fn pages<K>(
        &mut self,
        ns: &mut u64,
        mut read: impl FnMut(Option<K>, usize, &mut u64) -> Result<(String, Option<K>), String>,
    ) -> Result<String, String> {
        const PAGE_SIZE: usize = 256;
        let mut after = None;
        loop {
            let (output, next) = read(after, PAGE_SIZE, ns)?;
            let Some(key) = next else { return Ok(output) };
            let part = Response {
                id: self.id,
                ok: true,
                more: true,
                output,
                ..Default::default()
            };
            if !matches!(
                timeout(IO_TIMEOUT, transport::write(self.stream, &part, RESPONSE)).await,
                Ok(Ok(()))
            ) {
                // A partial frame cannot be followed by another response.
                self.failed = true;
                return Err("stream interrupted".into());
            }
            after = Some(key);
            tokio::task::yield_now().await;
        }
    }
}
```
