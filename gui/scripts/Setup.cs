// Zword-CN Windows x64 single-file installer. Build with package_cn.py.
// Uses only the framework and the exact verified full ZIP embedded at build time.
using System;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Windows.Forms;
using System.Threading;
using System.Security.Cryptography;
using System.Text;
[assembly: AssemblyTitle("Zword-CN Setup")]
[assembly: AssemblyProduct("Zword-CN")]
[assembly: AssemblyVersion("5.0.0.0")]
[assembly: AssemblyFileVersion("5.0.0.0")]

static class Setup
{
    const string Product = "Zword-CN 5.0.0";
    const string Bundle = "Zword-CN-v5.0.0-windows-x64";

    static string Hex(string path)
    {
        using (var s = File.OpenRead(path))
        using (var sha = SHA256.Create())
            return BitConverter.ToString(sha.ComputeHash(s)).Replace("-","").ToLowerInvariant();
    }

    static void Verify(string root)
    {
        var gui = Path.Combine(root,"zword-gui.exe");
        if (FileVersionInfo.GetVersionInfo(gui).ProductVersion != "5.0.0" ||
            !File.ReadAllText(Path.Combine(root,"THIRD-PARTY-NOTICES.txt")).Contains(Hex(gui)) ||
            Hex(Path.Combine(root,"zword.exe")) != "0c302f04abba7929da90f4e63d8788fde19b3dcdc54ef9615d955aa617f3364f" ||
            Hex(Path.Combine(root,"zword-mcp.exe")) != "0eaaa0a3379e5baab9a78d62dfb33781d5d794d1f7c62c4cba4f1160b8d8936b")
            throw new InvalidDataException("组件版本或 SHA-256 校验失败。");
    }

    static void MoveFolder(string source, string destination)
    {
        for (int i=0;;i++)
        {
            if (Directory.Exists(destination) || File.Exists(destination))
                throw new IOException("目标已经存在 " + destination);
            try { Directory.Move(source,destination); return; }
            catch (Exception e)
            {
                int code = e.HResult & 65535;
                if (i >= 27 || (code != 5 && code != 32 && code != 33)) throw;
                Thread.Sleep(Math.Min(1000,50 << i));
            }
        }
    }

    static void CopyVerified(string source, string destination)
    {
        // A scanner can keep the original extracted EXE open. All files inside the
        // validated archive are opened read-only. Never overwrite another file.
        foreach (string path in Directory.GetFiles(source,"*",SearchOption.AllDirectories))
        {
            string relative=path.Substring(source.Length+1);
            string target=Path.Combine(destination,relative);
            Directory.CreateDirectory(Path.GetDirectoryName(target));
            File.Copy(path,target,false);
            if(Hex(path) != Hex(target)) throw new InvalidDataException("文件校验失败 " + relative);
        }
        Verify(destination);
    }

    static string Fingerprint(string root)
    {
        if((File.GetAttributes(root)&FileAttributes.ReparsePoint)!=0)
            throw new IOException("不能对链接目录执行回退。");
        string result = "";
        foreach(string name in new[]{"zword-gui.exe","zword.exe","zword-mcp.exe"})
        {
            string path=Path.Combine(root,name);
            if((File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0) throw new IOException("不支持链接文件。");
            result+=Hex(path);
        }
        return result;
    }

    static void Remember(string programs,string backup)
    {
        var record=Path.Combine(programs,"Zword-CN.previous.txt");
        var temp=record+"."+Guid.NewGuid().ToString("N");
        File.WriteAllLines(temp,new[]{Path.GetFileName(backup),Fingerprint(backup)},Encoding.ASCII);
        if(File.Exists(record)) File.Replace(temp,record,null);
        else File.Move(temp,record);
    }

    static void Restore(string programs,bool checkOnly,bool simulation)
    {
        var lines=File.ReadAllLines(Path.Combine(programs,"Zword-CN.previous.txt"),Encoding.ASCII);
        const string prefix="Zword-CN.backup-";
        Guid id;
        if(lines.Length!=2 || !lines[0].StartsWith(prefix,StringComparison.Ordinal)
           || !Guid.TryParseExact(lines[0].Substring(prefix.Length),"N",out id)
           || lines[0]!=prefix+id.ToString("N")) throw new IOException("无效的回退记录。");
        string backup=Path.Combine(programs,lines[0]);
        string current=Path.Combine(programs,"Zword-CN");
        if(Fingerprint(backup)!=lines[1]) throw new IOException("备份校验不匹配，已取消。");
        Fingerprint(current);
        string version=FileVersionInfo.GetVersionInfo(Path.Combine(backup,"zword-gui.exe")).ProductVersion;
        if(checkOnly) return;
        if(!simulation && MessageBox.Show("请保存工作并退出 Zword-CN。将恢复版本 "+version+"，同时保留当前程序。配置文件不会被替换。是否继续？",
            Product,MessageBoxButtons.OKCancel,MessageBoxIcon.Warning)!=DialogResult.OK) return;
        if(!simulation && Process.GetProcessesByName("zword-gui").Length!=0) throw new IOException("请先关闭 Zword-CN。");
        string displaced=Path.Combine(programs,prefix+Guid.NewGuid().ToString("N"));
        MoveFolder(current,displaced);
        try{MoveFolder(backup,current);}
        catch{MoveFolder(displaced,current);throw;}
        try{Remember(programs,displaced);}
        catch{MoveFolder(current,backup);MoveFolder(displaced,current);throw;}
    }

    static void Install(string root, string programs)
    {
        string current = Path.Combine(programs,"Zword-CN");
        string app = Path.Combine(current,"zword-gui.exe");
        string backup = Path.Combine(programs,"Zword-CN.backup-" + Guid.NewGuid().ToString("N"));
        string empty = Path.Combine(Path.GetDirectoryName(root),"new");
        Directory.CreateDirectory(empty);
        bool wasInstalled = Directory.Exists(current);
        if (wasInstalled)
        {
            if ((File.GetAttributes(current) & FileAttributes.ReparsePoint)!=0 || !File.Exists(app) ||
                !(FileVersionInfo.GetVersionInfo(app).ProductName ?? "").StartsWith("Zword-CN ",StringComparison.Ordinal))
                throw new IOException("无法识别旧安装目录，已停止升级。");
            foreach (var proc in Process.GetProcessesByName("zword-gui"))
            using (proc)
            {
                string path;
                try { path=proc.MainModule.FileName; }
                catch (InvalidOperationException) {continue;}
                if (String.Equals(path,app,StringComparison.OrdinalIgnoreCase))
                    throw new IOException("请保存工作并退出旧版后重试。");
            }
            MoveFolder(current,backup);
        }
        bool placed = false;
        try
        {
            // Claim a fresh directory before copying. The original remains intact
            // in the backup directory until the new installation has been verified.
            MoveFolder(empty,current);
            placed=true;
            CopyVerified(root,current);
            if(wasInstalled) Remember(programs,backup);
        }
        catch
        {
            if (placed) MoveFolder(current,empty);
            if (wasInstalled) MoveFolder(backup,current);
            throw;
        }
        try
        {
            dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell",true));
            foreach (var folder in new [] { Environment.SpecialFolder.DesktopDirectory, Environment.SpecialFolder.Programs })
            {
                var folderPath = Environment.GetFolderPath(folder);
                if(String.IsNullOrEmpty(folderPath)) continue;
                var path = Path.Combine(folderPath,"Zword-CN.lnk");
                dynamic link = shell.CreateShortcut(path);
                if(File.Exists(path) && !String.Equals((string)link.TargetPath,app,StringComparison.OrdinalIgnoreCase)) continue;
                link.TargetPath=app;
                link.WorkingDirectory=current;
                link.IconLocation=app+",0";
                link.Description=Product;
                link.Save();
            }
        }
        catch(Exception e)
        {
            throw new IOException("程序已安装，快捷方式未能创建。请直接打开 " + app,e);
        }
        Console.WriteLine(current);
        if(wasInstalled) Console.WriteLine(backup);
    }

    [STAThread]
    static int Main(string[] args)
    {
        if(args.Length==1 && (args[0]=="--rollback" || args[0]=="--check-backup"))
        {
            try{
                Restore(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Programs"),args[0]=="--check-backup",false);
                return 0;
            }catch(Exception ex){
                if(args[0]=="--rollback") MessageBox.Show(ex.Message,Product);
                return 3;
            }
        }
        bool verify = args.Length == 1 && args[0] == "--check-only";
        bool unattended = args.Length == 1 && args[0] == "--install";
        if (args.Length > 0 && !verify && !unattended) return 2;
        bool interactive = !verify && !unattended;
        if (interactive && MessageBox.Show(
            "将为当前用户安装或升级 Zword-CN，并保留旧版。请先保存工作并退出旧版。\n\n继续安装？",
            Product,MessageBoxButtons.OKCancel,MessageBoxIcon.Information) != DialogResult.OK) return 1;
        try
        {
            var assembly = Assembly.GetExecutingAssembly();
            using (Stream zip = assembly.GetManifestResourceStream("full.zip"))
            using (Stream digest = assembly.GetManifestResourceStream("full.sha256"))
            using (var sha = SHA256.Create())
            {
                string expected = new StreamReader(digest, Encoding.ASCII).ReadLine().Split(' ')[0];
                string hash = BitConverter.ToString(sha.ComputeHash(zip)).Replace("-", "");
                if (!String.Equals(expected,hash,StringComparison.OrdinalIgnoreCase))
                    throw new InvalidDataException("安装包校验失败。");
                zip.Position = 0;
                string parent = Path.GetFullPath(verify ? Path.GetTempPath() :
                    Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Programs"));
                Directory.CreateDirectory(parent);
                string stage = Path.Combine(parent,"Zword-CN-" + Guid.NewGuid().ToString("N"));
                if (Directory.Exists(stage)) throw new IOException("临时目录已经存在。");
                Directory.CreateDirectory(stage);
                try
                {
                    using (var package = new ZipArchive(zip,ZipArchiveMode.Read))
                        package.ExtractToDirectory(stage);
                    string root = Path.Combine(stage,Bundle);
                    Verify(root);
                    if (verify)
                    {
                        var testBackup=Path.Combine(stage,"Zword-CN.backup-"+Guid.NewGuid().ToString("N"));
                        // The extracted files may still have open scanner handles.
                        // Exercise the directory swap on two independent verified copies.
                        CopyVerified(root,testBackup);
                        CopyVerified(root,Path.Combine(stage,"Zword-CN"));
                        Remember(stage,testBackup);
                        Restore(stage,false,true);
                        Restore(stage,true,true);
                        Verify(Path.Combine(stage,"Zword-CN"));
                    }
                    else Install(root,parent);
                }
                finally
                {
                    // Only the random, direct child created by this invocation is disposable.
                    var child = new DirectoryInfo(stage);
                    if (child.Exists && child.Parent != null &&
                        String.Equals(child.Parent.FullName.TrimEnd('\\'),parent.TrimEnd('\\'),StringComparison.OrdinalIgnoreCase)
                        && child.Name.StartsWith("Zword-CN-",StringComparison.Ordinal)
                        && (child.Attributes & FileAttributes.ReparsePoint)==0)
                    {
                        try { child.Delete(true); } catch (IOException) {} catch (UnauthorizedAccessException) {}
                    }
                }
            }
            if (interactive) MessageBox.Show("安装完成。请从桌面或开始菜单打开 Zword-CN。",Product);
            return 0;
        }
        catch (Exception e)
        {
            if(interactive) MessageBox.Show("安装失败。请检查当前安装或改用完整 ZIP。\n\n" + e.Message,
                Product, MessageBoxButtons.OK, MessageBoxIcon.Error);
            Console.Error.WriteLine(e.ToString());
            return 1;
        }
    }
}
