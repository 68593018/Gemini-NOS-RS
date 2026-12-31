# RS-T31 正式架构审核

用户裁决 **CONDITIONAL READY**。正式关闭为 **CLOSED WITH KNOWN LIMITATIONS**。main 从 53344841b1c8fcada1c968bb147e45391089d7d6 快进至 da47470e84a6c223327edf0d2ecb2dd1488f4cf7，rs-t32 以相同提交起步。最终分支 [Verify 52874402611](evidence/RS-T32/t31.json)，合入后 [Verify 52878026483](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52878026483)。关闭记录随下一分支归档。

[V32 FAIL](RS-T31-known-limitations.md) 保留。默认 Linux 策略下更换唯一同子网主地址可能撤销经该口网关的静态路由，RIB/FIB 仍显示安装，真实转发可能中断。按 tools/t31/README.md 构建 T30 A 与 T31 B 后执行 bash tools/t30/r2/net.sh tools/t31/replacement.py B，对照 renumber 与 renumber-A。后续仅按实际业务需求处理，Interface 和 Forwarding 优先参考原 C/C++ Gemini-NOS。不验证原 NOS 是否同样受影响，不新增 RS-ADJ-37，不启动 RS-T31-R1，不设独立优化专项。V2、V45 及全部历史限制原样继承，见[矩阵](RS-T31-verification.md)。
