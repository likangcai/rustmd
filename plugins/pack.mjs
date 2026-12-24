#!/usr/bin/env node
/**
 * rustmd 插件打包脚本：
 *   node plugins/pack.mjs [--skip-build]
 *
 * 1. cargo build --release 各插件（--skip-build 跳过）
 * 2. 生成 manifest.json + plugin.json 并打包 zip（PowerShell Compress-Archive）
 * 3. 输出 sha256 / size，并生成 builtin_catalog 更新片段
 *
 * 产物位于 plugins/dist/，上传到 GitHub Releases 的 `plugins` 标签即可：
 *   gh release create plugins plugins/dist/*.zip --title "rustmd plugins"
 * （或在 GitHub 网页 Release 中上传，tag 命名为 plugins）
 */
import { execSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.dirname(fileURLToPath(import.meta.url));
const dist = path.join(root, 'dist');
const skipBuild = process.argv.includes('--skip-build');
const API_VERSION = 1;

// 平台架构标签（os-arch），如 windows-x86_64；zipName 中以 ${platformTag} 占位
const osTag = { win32: 'windows', darwin: 'macos', linux: 'linux' }[process.platform] ?? process.platform;
const archTag = { x64: 'x86_64', arm64: 'aarch64' }[process.arch] ?? process.arch;
const platformTag = `${osTag}-${archTag}`;
// 可执行扩展名平台感知：.exe 仅 Windows
const exeExt = osTag === 'windows' ? '.exe' : '';
const isWindows = osTag === 'windows';

const PLUGINS = [
  {
    id: 'typst_export',
    crate: 'typst-export',
    bin: `typst-export${exeExt}`,
    zipName: `typst-export-v0.1.1-${platformTag}/typst_export.zip`,
    version: '0.1.1',
    name: 'Typst 排版导出',
    description: 'Markdown → Typst 源文件；检测到 Typst CLI 时编译 PDF / SVG / PNG（多页 PNG 打包 ZIP）。',
    category: 'PDF / 排版与字体',
    license: 'Apache-2.0',
    capabilities: ['export_typst'],
    platforms: ['windows', 'macos', 'linux'],
  },
  {
    id: 'convert_md',
    crate: 'convert-md',
    bin: `convert-md${exeExt}`,
    zipName: `convert-md-v0.1.1-${platformTag}/convert_md.zip`,
    version: '0.1.1',
    name: '文件转 MD 引擎',
    description: 'Word(.docx) / EPUB / HTML → Markdown 基础转换（标题、粗斜体、列表、表格、超链接）。',
    category: '文件转换',
    license: 'MIT',
    capabilities: ['convert_to_md'],
    platforms: ['windows', 'macos', 'linux'],
  },
  {
    id: 'shell_integration',
    crate: 'shell-integration',
    bin: `shell-integration${exeExt}`,
    zipName: `shell-integration-v0.1.1-${platformTag}/shell_integration.zip`,
    version: '0.1.1',
    name: '右键 Shell 集成',
    description: '在 Windows 资源管理器右键菜单中添加「用 rustmd 打开」（add/remove/status）。',
    category: '系统集成',
    license: 'MIT',
    capabilities: ['shell_integration'],
    platforms: ['windows'],
  },
  {
    id: 'cjk_fonts',
    crate: 'cjk-fonts',
    bin: `cjk-fonts${exeExt}`,
    zipName: `cjk-fonts-v0.1.0-${platformTag}/cjk_fonts.zip`,
    version: '0.1.0',
    name: 'CJK 字体子集',
    description: 'Noto CJK 字体子集：随包分发字体文件，供 typst_export 联动解决 Linux 中文 PDF 方块。',
    category: 'PDF / 排版与字体',
    license: 'OFL-1.1',
    capabilities: ['cjk_fonts'],
    platforms: ['windows', 'macos', 'linux'],
    // 打包时下载并随包分发的字体资产（缓存于 dist/fonts-cache）
    fonts: [
      'https://github.com/notofonts/noto-cjk/raw/main/Sans/OTF/SimplifiedChinese/NotoSansCJKsc-Regular.otf',
      'https://github.com/notofonts/noto-cjk/raw/main/Sans/OTF/SimplifiedChinese/NotoSansCJKsc-Bold.otf',
      'https://github.com/notofonts/noto-cjk/raw/main/Serif/OTF/SimplifiedChinese/NotoSerifCJKsc-Regular.otf',
    ],
  },
  {
    id: 'omml_word',
    crate: 'omml-word',
    bin: `omml-word${exeExt}`,
    zipName: `omml-word-v0.1.0-${platformTag}/omml_word.zip`,
    version: '0.1.0',
    name: 'OMML 原生公式 Word',
    description: '将 LaTeX 公式转换为 Word 原生可编辑 OMML（基础子集：分数/上下标/根号/希腊字母/常用符号）。',
    category: 'Word 增强',
    license: 'MIT',
    capabilities: ['latex_to_omml'],
    platforms: ['windows', 'macos', 'linux'],
  },
];

if (!fs.existsSync(dist)) fs.mkdirSync(dist, { recursive: true });

for (const p of PLUGINS) {
  // 平台不匹配的插件跳过打包（如 shell_integration 仅 Windows）
  if (!p.platforms.includes(osTag)) {
    console.log(`\n=== 跳过 ${p.id}（不支持 ${osTag}）===`);
    continue;
  }
  const crateDir = path.join(root, p.crate);
  if (!skipBuild) {
    console.log(`\n=== 构建 ${p.id} ===`);
    execSync('cargo build --release', { cwd: crateDir, stdio: 'inherit' });
  }
  const binPath = path.join(crateDir, 'target', 'release', p.bin);
  if (!fs.existsSync(binPath)) {
    console.error(`缺少产物: ${binPath}`);
    process.exit(1);
  }

  const exeSize = fs.statSync(binPath).size;
  const manifest = {
    id: p.id,
    name: p.name,
    description: p.description,
    category: p.category,
    version: p.version,
    apiVersion: API_VERSION,
    platforms: p.platforms,
    // GitHub Release 资产为扁平命名，不允许子目录：zipName 中的 / 打包时替换为 -
    downloadUrl: `https://github.com/likangcai/rustmd/releases/download/plugins/${p.zipName.replace('/', '-')}`,
    sizeBytes: exeSize,
    installedSizeBytes: exeSize,
    sha256: '',
    license: p.license,
  };
  // 自检：PluginManifest（serde）全字段必填，缺失任一字段会导致离线导入解析失败
  const required = ['id', 'name', 'description', 'category', 'version', 'apiVersion', 'platforms', 'downloadUrl', 'sizeBytes', 'installedSizeBytes', 'sha256', 'license'];
  const missing = required.filter((k) => manifest[k] === undefined || manifest[k] === null);
  if (missing.length) {
    console.error(`manifest.json 缺少必填字段: ${missing.join(', ')}`);
    process.exit(1);
  }
  const descriptor = {
    protocolVersion: 2,
    entry: p.bin,
    capabilities: p.capabilities,
    timeoutSecs: 180,
    description: p.description,
  };

  const manifestPath = path.join(dist, 'manifest.json');
  fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2));
  const descriptorPath = path.join(dist, 'plugin.json');
  fs.writeFileSync(descriptorPath, JSON.stringify(descriptor, null, 2));

  // 打包暂存目录：manifest.json + plugin.json + 可执行文件（+ 可选 fonts/ 资产子目录）
  const staging = path.join(dist, `.staging-${p.id}`);
  fs.rmSync(staging, { force: true, recursive: true });
  fs.mkdirSync(staging, { recursive: true });
  fs.copyFileSync(manifestPath, path.join(staging, 'manifest.json'));
  fs.copyFileSync(descriptorPath, path.join(staging, 'plugin.json'));
  fs.copyFileSync(binPath, path.join(staging, path.basename(binPath)));

  // cjk_fonts：下载并随包分发 Noto CJK 字体（缓存于 dist/fonts-cache，避免重复下载）
  if (p.fonts) {
    const cacheDir = path.join(dist, 'fonts-cache');
    const fontsDir = path.join(staging, 'fonts');
    fs.mkdirSync(fontsDir, { recursive: true });
    for (const url of p.fonts) {
      const dest = path.join(cacheDir, path.basename(url));
      if (!fs.existsSync(dest)) {
        console.log(`下载字体 ${path.basename(dest)} …`);
        execSync(`curl -L --fail -o "${dest}" "${url}"`, { stdio: 'inherit' });
      }
      fs.copyFileSync(dest, path.join(fontsDir, path.basename(dest)));
    }
  }

  const zipPath = path.join(dist, p.zipName.replace('/', '-'));
  fs.rmSync(zipPath, { force: true });
  console.log(`打包 ${path.basename(zipPath)}`);
  // Windows 用 Compress-Archive；macOS/Linux 用 zip CLI（递归打包暂存目录内容，保留 fonts/ 子目录）
  if (isWindows) {
    execSync(
      `powershell -NoProfile -Command "Compress-Archive -Force -Path '${staging}\\*' -DestinationPath '${zipPath}'"`,
      { stdio: 'inherit' },
    );
  } else {
    execSync(`cd '${staging}' && zip -q -r '${zipPath}' .`, { stdio: 'inherit' });
  }
  fs.rmSync(staging, { force: true, recursive: true });
  fs.rmSync(manifestPath);
  fs.rmSync(descriptorPath);
  fs.rmSync(manifestPath);
  fs.rmSync(descriptorPath);

  const bytes = fs.readFileSync(zipPath);
  const sha256 = createHash('sha256').update(bytes).digest('hex');
  const binSize = fs.statSync(binPath).size;
  console.log(`  sha256: ${sha256}`);
  console.log(`  包体积: ${(bytes.length / 1024 / 1024).toFixed(2)} MB，安装体积约 ${(binSize / 1024 / 1024).toFixed(2)} MB`);
}

console.log('\n=== builtin_catalog 更新片段（复制到 src-tauri/src/plugins/manifest.rs）===');
for (const p of PLUGINS) {
  const bytes = fs.statSync(path.join(dist, p.zipName.replace('/', '-')));
  const binSize = fs.statSync(path.join(root, p.crate, 'target', 'release', p.bin)).size;
  console.log(`// ${p.id}`);
  console.log(`//   size_bytes: ${(bytes.size / 1024).toFixed(0)} * 1024,`);
  console.log(`//   installed_size_bytes: ${(binSize / 1024).toFixed(0)} * 1024,`);
}
console.log('\nsha256 见上方输出（写入各 catalog 条目的 sha256 字段以启用官方哈希校验）。');
console.log(`发布步骤：在 GitHub Releases 创建 tag 为 plugins 的 Release，上传 plugins/dist/ 下的全部 zip（扁平命名：<crate>-v<version>-<os>-<arch>.zip，与 builtin_catalog 的 download_url_candidates 平台化候选一一对应）。`);
