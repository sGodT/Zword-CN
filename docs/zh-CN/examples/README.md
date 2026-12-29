# Zword-CN 练习文件

## 编译第一个阅读样例

下载 [zword-demo.c](zword-demo.c)，在已安装 GCC 的环境中运行下面的命令。输出文件供 Zword-CN 读取，无需启动目标程序。

```powershell
gcc -O2 -c .\zword-demo.c -o .\zword-handbook-demo.o
```

在 Zword-CN 按 Ctrl + O 选择生成的目标文件，找到 `add_seven`。参照[第一次练习](../USER-GUIDE.md#第一次练习)核对两个输入并导出已核实报告。

## 从 DeepSeek Harness 打开样例

将 [zword-dsh.patch.yml](zword-dsh.patch.yml) 和编译好的目标文件放在同一工作目录。按[接入指南](../DEEPSEEK-HARNESS.md)生成本机配置，核对程序路径与专用导入目录。模板使用占位符，不能直接启动。请保留个人配置在仓库之外。

## 试用本地检索与扩展

以下文件仅用于演示，可以直接从源码目录导入。

1. 新建空白项目，打开「项目记忆」，导入 [arithmetic.txt](arithmetic.txt)。文件中只有一个英文单词 `sum`。搜索「求和」，精确文本检索没有匹配。
2. 点「加载词向量」选择 [terms.vec](terms.vec)。索引重建后再搜「求和」，结果应为 `[arithmetic.txt L1] sum`。点「跳到原文」核对。点「重置模型」可恢复默认哈希检索。
3. 打开「扩展」，导入 [reading.json](reading.json)，检查两条问题模板后手动启用。打开自己编译的示例文件并选中代码，在助手中选择「例子与边界」，核对发送内容。验证检索无需调用模型。

示例词向量手工为三个概念分配不同坐标，仅验证检索流程，不适合作为通用中文语义模型。
