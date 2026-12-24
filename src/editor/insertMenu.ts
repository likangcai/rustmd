import { h } from '../ui';
import type { CodeEditor } from './cm';
import type { TocItem } from '../types';

/** 插入操作上下文：封装编辑器光标插入能力与当前文档 TOC。 */
export interface InsertContext {
  editor: CodeEditor;
  toc: TocItem[];
  insert: (text: string) => void;
  wrap: (prefix: string, suffix: string, placeholder: string) => void;
}

export interface LeafItem {
  label: string;
  icon: string;
  /** 可选徽标底色（如代码块语言的彩色 monogram 图标）。 */
  iconBg?: string;
  /** 徽标文字颜色，默认白色。 */
  iconColor?: string;
  run: (ctx: InsertContext) => void;
}

/** 图标 span：带 iconBg 时渲染为彩色语言徽标（借鉴 mdput），否则走普通文本图标。 */
function iconSpan(item: { icon: string; iconBg?: string; iconColor?: string }): HTMLElement {
  if (!item.iconBg) {
    return h('span', { class: 'insert-icon', text: item.icon });
  }
  // 彩色徽标：固定尺寸 + 居中，颜色由条目声明；尺寸排版走 .lang-badge
  return h('span', {
    class: 'insert-icon lang-badge',
    text: item.icon,
    style: `background:${item.iconBg};color:${item.iconColor ?? '#fff'}`,
  });
}

/** 可拾取面板（Emoji / 特殊字符）：点击后弹出分类网格，点选字符直接插入。 */
interface PickerGroup {
  label: string;
  icon: string;
  categories: { name: string; chars: string[] }[];
}

interface SubMenuGroup {
  label: string;
  icon: string;
  items: LeafItem[];
}

type MenuEntry = SubMenuGroup | PickerGroup | LeafItem;

const isPicker = (e: MenuEntry): e is PickerGroup => 'categories' in e;
const isSubMenu = (e: MenuEntry): e is SubMenuGroup => 'items' in e;

// ---------------------------------------------------------------------------
// Emoji 分类数据（借鉴 mdput 的分类面板）
// ---------------------------------------------------------------------------

export const EMOJI_CATEGORIES: { name: string; chars: string[] }[] = [
  {
    name: '表情',
    chars: '😄 😁 😆 😂 🤣 😊 😇 🙂 🙃 😉 😍 🥰 😘 😗 😙 😚 😋 😜 🤪 🤨 🧐 🤓 😎 🥳 😏 😒 🙄 😬 🤥 😌 😔 😪 🤤 😴 😷 🤒 🤕 🤢 🤮 🥵 🥶 😵 🤯 🤠 🥸 😈 👿 💀 👻 👽 🤖 💩 😺 😸 😹 😻 🙀 😿 😾'.split(' '),
  },
  {
    name: '人物',
    chars: '👶 🧒 👦 👧 🧑 👱 👨 🧔 👩 🧓 👴 👵 🙍 🙎 🙅 🙆 💁 🙋 🧏 🙇 🤦 🤷 👮 🕵 💂 🥷 👷 🤴 👸 👳 👲 🧕 👱‍♀️ 🤰 🤱 👼 🎅 🤶 🧙 🧚 🧛 🧜 🧟 🧞 💃 🕺 👫 👭 👬 👶'.split(' '),
  },
  {
    name: '动作',
    chars: '💪 🤖 🦾 🖐 ✋ 🤛 🤜 👏 🙌 👐 🤲 🤝 🙏 ✍ 💅 🤳 💪 🦵 🦶 👂 👃 🧠 🫀 🦷 👀 👁 👅 👄 💋 🩸 🦴 🗣 👤 👥 👋 🤚 🖖 👌 🤌 🤏 ✌ 🤞 🫰 🤟 🤘 🤙 👈 👉 👆 👇 ☝ 👍 👎 ✊ 👊 🤛 🤜'.split(' '),
  },
  {
    name: '自然',
    chars: '🐶 🐱 🐭 🐹 🐰 🦊 🐻 🐼 🐨 🐯 🦁 🐮 🐷 🐸 🐵 🙈 🙉 🙊 🐒 🐔 🐧 🐦 🐤 🦆 🦅 🦉 🦇 🐺 🐗 🐴 🦄 🐝 🐛 🦋 🐌 🐞 🐜 🕷 🦂 🐢 🐍 🦎 🦖 🐙 🦑 🦐 🦞 🦀 🐡 🐠 🐟 🐬 🐳 🐋 🦈 🐊 🐅 🐆 🦓 🦍 🐘 🦏 🐪 🦒 🐁 🐇 🐿 🦔 🐾 🌵 🌲 🌳 🌴 🌱 🌿 ☘ 🍀 🍁 🍂 🍃 🌾 🌺 🌻 🌹 🌷 🌼 🌸 💐 🌞 🌝 🌛 🌜 🌚 🌕 🌖 🌗 🌘 ⭐ 🌟 ✨ ⚡ ☄ 💫 ☀️ ⛅ ☁ 🌧 ⛈ 🌩 🌨 ❄ ☃ ⛄ 🌊 💧 ☂ ☔ 🌈'.split(' '),
  },
  {
    name: '食品',
    chars: '🍏 🍎 🍐 🍊 🍋 🍌 🍉 🍇 🍓 🫐 🍈 🍒 🍑 🥭 🍍 🥥 🥝 🍅 🍆 🥑 🥦 🥬 🥒 🌽 🥕 🧄 🧅 🥔 🍠 🥜 🌰 🍞 🥐 🥖 🥨 🧀 🥚 🍳 🧈 🥞 🧇 🥓 🥩 🍗 🍖 🌭 🍔 🍟 🍕 🥪 🥙 🧆 🌮 🌯 🥗 🥘 🍝 🍜 🍲 🍛 🍣 🍱 🥟 🍤 🍙 🍚 😅 🍢 🍡 🍧 🍨 🍦 🥧 🧁 🍰 🎂 🍮 🍭 🍬 🍫 🍿 🍩 🍪 🌰 🥛 🍼 ☕ 🍵 🧃 🥤 🍶 🍺 🍻 🥂 🍷 🥃 🍸 🍹 🧉'.split(' '),
  },
  {
    name: '出行',
    chars: '🚗 🚕 🚙 🚌 🚎 🏎 🚓 🚑 🚒 🚐 🛻 🚚 🚛 🚜 🛵 🏍 🛺 🚲 🛴 🚨 🚔 🚍 🚘 🚖 🚡 🚠 🚟 🚃 🚋 🚞 🚝 🚄 🚅 🚈 🚂 🚆 🚇 🚊 🚉 ✈ 🛫 🛬 🛩 💺 🛰 🚀 🛸 🚁 🛶 ⛵ 🚤 🛥 🛳 ⛴ 🚢 ⚓ 🪝 ⛽ 🚧 🚦 🚥 🗺 🗿 🗽 🗼 🏰 🏯 🎡 🎢 🎠 ⛲ ⛱ 🏖 🏝 🏜 🌋 ⛰ 🏔 🗻 🏕 🛖 🏠 🏡 🏘 🏚 🏗 🏭 🏢 🏬 🏣 🏤 🏥 🏦 🏨 🏪 🏫 🏩 💒 🏛 ⛪ 🕌 🛕 🛤 🛣 🗾 🎑 ⛩ 🕌'.split(' '),
  },
  {
    name: '活动',
    chars: '⚽ 🏀 🏈 ⚾ 🥎 🎾 🏐 🏉 🥏 🎱 🪀 🏓 🏸 🏒 🏑 🥍 🏏 🥅 ⛳ 🪁 🏹 🎣 🤿 🥊 🥋 🎽 🛹 🛼 🛷 ⛸ 🥌 🎿 ⛷ 🏂 🪂 🏋 🤼 🤸 ☁ 🤺 🤾 🏌 🏇 🧘 🏄 🏊 🤽 🚣 🧗 🚵 🚴 🏆 🥇 🥈 🥉 🏅 🎖 🏵 🎫 🎪 🤹 🎭 🎨 🎬 🎤 🎧 🎼 🎹 🥁 🎷 🎺 🎸 🪕 🎻 🎲 ♟ 🎯 🎳 🎮 🎰 🧩'.split(' '),
  },
  {
    name: '物品',
    chars: '⌚ 📱 💻 ⌨ 🖥 🖨 🖱 💽 💾 💿 📀 🧮 🎥 📷 📸 📹 📼 🔍 🔎 🕯 💡 🔦 🏮 📔 📕 📖 📗 📘 📙 📚 📓 📒 📃 📜 📄 📰 🗞 📑 🔖 🏷 💰 🪙 💴 💵 💶 💷 💸 💳 🧾 ✉ 📧 📨 📩 📤 📥 📦 📫 📪 📬 📭 📮 🗳 ✏ ✒ 🖋 🖊 🖌 🖍 📝 💼 📁 📂 🗂 📅 📆 🗒 🗓 📇 📈 📉 📊 📋 📌 📍 📎 🖇 📏 📐 ✂ 🗃 🗄 🗑 🔒 🔓 🔏 🔐 🔑 🗝 🔨 🪓 ⛏ ⚒ 🛠 🗡 ⚔ 🔫 🪃 🏹 🛡 🪚 🔧 🪛 🔩 ⚙ 🗜 ⚖ 🦯 🔗 ⛓ 🪝 🧰 🧲 ⚗ 🧪 🧫 🧬 🔬 🔭 📡 💉 💊 🩹 🩺 🚪 🛏 🛋 🪑 🚽 🪠 🚿 🛁 🪤 🧴 🧷 🧹 🧺 🧻 🧼 🪥 🧽 🧯 🛒 🚬 ⚰ 🪦 ⚱ 🗿 🪧 🪪'.split(' '),
  },
  {
    name: '穿戴',
    chars: '👓 🕶 🥽 🥼 🦺 👔 👕 👖 🧤 🧣 🧥 🧦 👗 👘 🥻 🩱 👙 🩲 👚 👛 👜 👝 🎒 👞 👟 🥾 🥿 👠 👡 👢 🩴 👑 👒 🎩 🎓 🧢 🪖 ⛑ 📿 💄 💍 💎 👋 🧤'.split(' '),
  },
  {
    name: '符号',
    chars: '❤ 🧡 💛 💚 💙 💜 🖤 🤍 🤎 💔 ❣ 💕 💞 💓 💗 💖 💘 💝 💟 ☮ ✝ ☪ ☸ ✡ 🔯 ☯ ☦ 🕎 ⛎ 🔱 🕊 ✝️ 🆚 ✅ ❌ ❎ ➕ ➖ ➗ ✖ 💠 ⚜ 🔰 ⭕ ❗ ❕ ❓ ❔ ‼ ⁉ 💯 🔥 ✨ 🌟 💫 💥 💢 💦 💨 🕳 💬 👁‍🗨 🗯 💭 🤥 ✔ ➿ 〽 ⚠ 🚸 🔱 ⚜ 🔰 ♻ ✅ ❇ ✳ ❎ 🌐 💱 ℹ Ⓜ 🛄 🛅 💲 🖹 🖺 🔰'.split(' '),
  },
  {
    name: '形状',
    chars: '⚫ ⚪ 🔴 🔵 🟣 🟢 🟡 🟠 🟤 🔶 🔷 🔸 🔹 🔺 🔻 💠 🔲 🔳 ⬛ ⬜ 🟫 🟧 🟦 🟨 🟪 🟥 ⬢ ⬡ ◼ ◻ ▣ ▤ ▥ ▦ ▧ ▨ ▧ ▩ ▪ ▫ ◾ ◽ ◯ ❂ ⦿ ⊙ ◎ ◉ ◍ ◌ ◔ ◑ ◕'.split(' '),
  },
  {
    name: '旗帜',
    chars: '🏁 🚩 🎌 🏴 🏳 🏳️‍🌈 🏴‍☠️ 🇨🇳 🇺🇸 🇯🇵 🇰🇷 🇬🇧 🇫🇷 🇩🇪 🇮🇹 🇪🇸 🇷🇺 🇧🇷 🇮🇳 🇦🇺 🇨🇦 🇸🇬 🇹🇭 🇻🇳 🇲🇾 🇮🇩 🇳🇿 🇲🇽 🇦🇷 🇪🇬 🇿🇦 🇸🇦 🇦🇪 🇹🇷 🇬🇷 🇳🇱 🇸🇪 🇳🇴 🇫🇮 🇩🇰 🇵🇱 🇺🇦 🇵🇹 🇧🇪 🇨🇭 🇦🇹 🇮🇪 🇮🇱 🇶🇦'.split(' '),
  },
  {
    name: '数字',
    chars: '0️⃣ 1️⃣ 2️⃣ 3️⃣ 4️⃣ 5️⃣ 6️⃣ 7️⃣ 8️⃣ 9️⃣ 🔟 💯 🔢 #️⃣ *️⃣ ▶️ ⏸ ⏹ ⏺ ⏏ ⏩ ⏪ ⏫ ⏬ ⏭ ⏮ 🔝 🔜 ↔️ ↕️ ↖️ ↗️ ↘️ ↙️ ↩️ ↪️ ⤴️ ⤵️ ™ © ® ℹ'.split(' '),
  },
];

// ---------------------------------------------------------------------------
// 特殊字符分类数据
// ---------------------------------------------------------------------------

export const CHAR_CATEGORIES: { name: string; chars: string[] }[] = [
  {
    name: '箭头符号',
    chars: '→ ← ↑ ↓ ↔ ↕ ⇒ ⇐ ⇔ ↦ ⇢ ⇉ ⇚ ⇛ ➔ ➜ ➤ ➢ ➣ ➥ ➦ ⤴ ⤵ ↺ ↻ ▶ ◀ ▲ ▼ ◀ ▷ ◁ △ ▽ ↞ ↠ ↟ ↡ ⬅ ➡ ⬆ ⬇ ⬈ ⬊ ⬉ ⬋ ⟵ ⟶ ⟷ ⟹'.split(' '),
  },
  {
    name: '装饰符号',
    chars: '✦ ✧ ★ ☆ ✪ ✫ ✬ ✭ ✮ ✯ ❋ ✿ ❀ ❁ ✾ ❃ ✺ ⚜ ❄ ❅ ❆ ✵ ❂ ⁂ ◈ ◇ ◉ ⊙ ◎ ✽ ✼ ❉ ✳ ✴ ☘ ⚚ ⚛ ☙ ❦ ❧ § ¶ † ‡ ◊ ⌘ ⎋'.split(' '),
  },
  {
    name: '希腊/数学符号',
    chars: 'α β γ δ ε ζ η θ ι κ λ μ ν ξ ο π ρ σ τ υ φ χ ψ ω Ω Δ Σ Π Φ Ψ Θ Λ Γ Ξ Β ∞ ∝ ∠ ∑ ∏ ∫ ∬ ≈ ≠ ≤ ≥ ± × ÷ √ ∂ ∇ ∈ ∉ ⊂ ⊃ ⊆ ⊇ ∪ ∩ ∀ ∃ ¬ ∧ ∨ ⊕ ⊗ ⊥ ∥ ⌊ ⌋ ℓ ℝ ℕ ℤ ℂ'.split(' '),
  },
];

// ---------------------------------------------------------------------------
// 插入菜单数据（参考 mdput）
// ---------------------------------------------------------------------------

export function buildInsertMenu(): MenuEntry[] {
  return [
    {
      label: '链接 / 图片',
      icon: '🔗',
      items: [
        { label: '链接', icon: '🔗', run: (c) => c.wrap('[', '](https://)', '链接文字') },
        { label: '带标题链接', icon: '🏷', run: (c) => c.wrap('[', '](https:// "标题")', '链接文字') },
        { label: '图片', icon: '🖼', run: (c) => c.wrap('![', '](image.png)', '图片描述') },
        { label: '图片链接', icon: '🔗', run: (c) => c.insert('[![图片描述](image.png)](https://)') },
        { label: '自动链接', icon: '🌐', run: (c) => c.insert('<https://example.com>') },
        {
          label: '引用式链接',
          icon: '📑',
          run: (c) => c.insert('[链接文字][1]\n\n[1]: https://example.com'),
        },
        {
          label: '引用式图片',
          icon: '📑',
          run: (c) => c.insert('![图片描述][1]\n\n[1]: image.png'),
        },
        { label: '邮箱链接', icon: '📧', run: (c) => c.insert('<name@example.com>') },
        { label: '图片尺寸', icon: '📐', run: (c) => c.insert('<img src="image.png" width="300" alt="图片描述" />') },
        {
          label: '图片居中',
          icon: '🎯',
          run: (c) => c.insert('<div align="center">\n\n<img src="image.png" width="400" alt="图片描述" />\n\n</div>'),
        },
      ],
    },
    {
      label: '音视频',
      icon: '🎬',
      items: [
        { label: '视频', icon: '🎥', run: (c) => c.insert('<video src="video.mp4" controls width="480"></video>') },
        { label: '音频', icon: '🎵', run: (c) => c.insert('<audio src="audio.mp3" controls></audio>') },
        { label: '内嵌网页', icon: '🖥', run: (c) => c.insert('<iframe src="https://example.com" width="600" height="400"></iframe>') },
      ],
    },
    {
      label: 'HTML 布局',
      icon: '🧱',
      items: [
        {
          label: '容器',
          icon: '📦',
          run: (c) => c.insert('<div style="border:1px solid #ddd;border-radius:8px;padding:16px">\n\n容器内容\n\n</div>'),
        },
        {
          label: '多列布局',
          icon: '🧩',
          run: (c) =>
            c.insert(
              '<div style="display:flex;gap:16px">\n\n<div style="flex:1">\n\n**左列**\n\n左列内容\n\n</div>\n\n<div style="flex:1">\n\n**右列**\n\n右列内容\n\n</div>\n\n</div>',
            ),
        },
        {
          label: '居中',
          icon: '🎯',
          run: (c) => c.insert('<div align="center">\n\n居中内容\n\n</div>'),
        },
        {
          label: '卡片网格',
          icon: '🗂',
          run: (c) =>
            c.insert(
              '<div style="display:grid;grid-template-columns:repeat(3,1fr);gap:12px">\n\n<div style="border:1px solid #ddd;border-radius:8px;padding:12px">\n\n**卡片一**\n\n内容\n\n</div>\n\n<div style="border:1px solid #ddd;border-radius:8px;padding:12px">\n\n**卡片二**\n\n内容\n\n</div>\n\n<div style="border:1px solid #ddd;border-radius:8px;padding:12px">\n\n**卡片三**\n\n内容\n\n</div>\n\n</div>',
            ),
        },
        {
          label: '进度条',
          icon: '📊',
          run: (c) =>
            c.insert(
              '<div style="background:#e9ecef;border-radius:10px;max-width:320px;height:18px;overflow:hidden">\n\n<div style="background:#42b883;color:#fff;text-align:center;font-size:12px;line-height:18px;width:60%">60%</div>\n\n</div>',
            ),
        },
        {
          label: '环形图',
          icon: '🍩',
          run: (c) =>
            c.insert(
              '<svg width="120" height="120" viewBox="0 0 36 36">\n  <circle cx="18" cy="18" r="15.9" fill="none" stroke="#e9ecef" stroke-width="3.8"></circle>\n  <circle cx="18" cy="18" r="15.9" fill="none" stroke="#42b883" stroke-width="3.8" stroke-dasharray="65 35" stroke-dashoffset="25" stroke-linecap="round"></circle>\n  <text x="18" y="20.5" text-anchor="middle" font-size="7">65%</text>\n</svg>',
            ),
        },
      ],
    },
    {
      label: '数学公式',
      icon: '🧮',
      items: [
        { label: '行内公式', icon: '√', run: (c) => c.wrap('$', '$', 'E = mc^2') },
        { label: '二次方程求根', icon: '🧮', run: (c) => c.insert('$$x = \\frac{-b \\pm \\sqrt{b^2-4ac}}{2a}$$') },
        { label: '高斯积分', icon: '∫', run: (c) => c.insert('$$\\int_{-\\infty}^{\\infty} e^{-x^2}\\,dx = \\sqrt{\\pi}$$') },
        { label: '矩阵', icon: '🔲', run: (c) => c.insert('$$\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}$$') },
        {
          label: '对齐公式组',
          icon: '⇔',
          run: (c) => c.insert('$$\\begin{aligned} a &= b + c \\\\ &= d + e \\end{aligned}$$'),
        },
        { label: '求和与极限', icon: 'Σ', run: (c) => c.insert('$$\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}$$') },
        { label: '分数', icon: '½', run: (c) => c.wrap('$', '$', '\\frac{a}{b}') },
        { label: '根号', icon: '√', run: (c) => c.wrap('$', '$', '\\sqrt{x}') },
        { label: '上标', icon: 'x²', run: (c) => c.wrap('$', '$', 'x^{2}') },
        { label: '下标', icon: 'x₂', run: (c) => c.wrap('$', '$', 'x_{2}') },
        { label: '求和', icon: 'Σ', run: (c) => c.wrap('$', '$', '\\sum_{i=1}^{n} a_i') },
        { label: '积分', icon: '∫', run: (c) => c.wrap('$', '$', '\\int_{a}^{b} f(x)\\,dx') },
        { label: '极限', icon: '∞', run: (c) => c.wrap('$', '$', '\\lim_{x \\to \\infty} f(x)') },
        { label: '括号', icon: '()', run: (c) => c.wrap('$', '$', '\\left( \\frac{a}{b} \\right)') },
        { label: '向量', icon: '➡', run: (c) => c.wrap('$', '$', '\\vec{v}') },
        {
          label: '分段函数',
          icon: 'ƒ',
          run: (c) => c.insert('$$f(x) = \\begin{cases} x, & x \\ge 0 \\\\ -x, & x < 0 \\end{cases}$$'),
        },
        { label: '方括号矩阵', icon: '🔲', run: (c) => c.insert('$$\\begin{bmatrix} a & b \\\\ c & d \\end{bmatrix}$$') },
        { label: '行列式', icon: '‖', run: (c) => c.insert('$$\\begin{vmatrix} a & b \\\\ c & d \\end{vmatrix} = ad - bc$$') },
        { label: '二项式系数', icon: '🧮', run: (c) => c.wrap('$', '$', '\\binom{n}{k}') },
        { label: '导数', icon: 'ƒ′', run: (c) => c.wrap('$', '$', '\\frac{dy}{dx}') },
        { label: '偏导数', icon: '∂', run: (c) => c.wrap('$', '$', '\\frac{\\partial f}{\\partial x}') },
        { label: '范数', icon: '‖', run: (c) => c.wrap('$', '$', '\\lVert x \\rVert') },
        { label: '绝对值', icon: '|x|', run: (c) => c.wrap('$', '$', '\\left| x \\right|') },
        { label: '梯度', icon: '∇', run: (c) => c.wrap('$', '$', '\\nabla f') },
        { label: '正负号', icon: '±', run: (c) => c.wrap('$', '$', 'a \\pm b') },
      ],
    },
    {
      label: 'Mermaid 图表',
      icon: '📊',
      items: [
        {
          label: '流程图',
          icon: '🔀',
          run: (c) => c.insert('\n```mermaid\nflowchart TD\n    A[开始] --> B{判断}\n    B -- 是 --> C[执行]\n    B -- 否 --> D[结束]\n```\n'),
        },
        {
          label: '时序图',
          icon: '💬',
          run: (c) =>
            c.insert('\n```mermaid\nsequenceDiagram\n    participant A as 客户端\n    participant B as 服务端\n    A->>B: 请求数据\n    B-->>A: 返回响应\n```\n'),
        },
        {
          label: '类图',
          icon: '🏷',
          run: (c) =>
            c.insert('\n```mermaid\nclassDiagram\n    class Animal {\n        +String name\n        +makeSound()\n    }\n    Animal <|-- Dog\n```\n'),
        },
        {
          label: '状态图',
          icon: '🔀',
          run: (c) =>
            c.insert('\n```mermaid\nstateDiagram-v2\n    [*] --> 空闲\n    空闲 --> 运行: 启动\n    运行 --> [*]: 停止\n```\n'),
        },
        {
          label: '甘特图',
          icon: '📅',
          run: (c) =>
            c.insert(
              '\n```mermaid\ngantt\n    title 项目计划\n    dateFormat YYYY-MM-DD\n    section 阶段一\n    需求分析 :a1, 2025-01-01, 15d\n    设计开发 :after a1, 20d\n    section 阶段二\n    测试上线 :2025-02-10, 10d\n```\n',
            ),
        },
        {
          label: '饼图',
          icon: '🥧',
          run: (c) => c.insert('\n```mermaid\npie\n    title 占比\n    "部分一" : 40\n    "部分二" : 35\n    "部分三" : 25\n```\n'),
        },
        {
          label: '思维导图',
          icon: '🧠',
          run: (c) => c.insert('\n```mermaid\nmindmap\n  root((主题))\n    分支一\n      子节点\n    分支二\n      子节点\n```\n'),
        },
        {
          label: 'ER 图',
          icon: '🗄',
          run: (c) =>
            c.insert('\n```mermaid\nerDiagram\n    USER ||--o{ ORDER : places\n    ORDER ||--|{ ITEM : contains\n```\n'),
        },
        {
          label: '旅程图',
          icon: '🗺',
          run: (c) =>
            c.insert('\n```mermaid\njourney\n    title 用户旅程\n    section 发现\n      访问首页: 5: 用户\n      注册账号: 3: 用户\n```\n'),
        },
        {
          label: 'Git 图',
          icon: '🔗',
          run: (c) =>
            c.insert('\n```mermaid\ngitGraph\n    commit id: "init"\n    branch dev\n    commit id: "feature"\n    checkout main\n    merge dev\n```\n'),
        },
        {
          label: '时间线',
          icon: '📈',
          run: (c) =>
            c.insert('\n```mermaid\ntimeline\n    title 发展历程\n    2024 : 项目启动\n    2025 : v1.0 发布\n```\n'),
        },
        {
          label: '四象限图',
          icon: '🎯',
          run: (c) =>
            c.insert(
              '\n```mermaid\nquadrantChart\n    title 四象限分析\n    x-axis 低 --> 高\n    y-axis 低 --> 高\n    quadrant-1 重点投入\n    quadrant-2 保持优势\n    Item A: [0.3, 0.6]\n    Item B: [0.7, 0.8]\n```\n',
            ),
        },
        {
          label: '子图',
          icon: '🧩',
          run: (c) =>
            c.insert(
              '\n```mermaid\nflowchart TB\n    subgraph one[子图一]\n        A1 --> A2\n    end\n    subgraph two[子图二]\n        B1 --> B2\n    end\n    A1 --> B1\n```\n',
            ),
        },
        {
          label: '节点样式',
          icon: '🎨',
          run: (c) =>
            c.insert(
              '\n```mermaid\nflowchart LR\n    A[默认节点]:::highlight --> B[目标节点]\nclassDef highlight fill:#f96,stroke:#333,stroke-width:2px;\n```\n',
            ),
        },
        {
          label: '柱状图',
          icon: '📊',
          run: (c) =>
            c.insert(
              '\n```mermaid\nxychart-beta\n    title "月度销量"\n    x-axis ["一月", "二月", "三月"]\n    y-axis "数量" 0 --> 100\n    bar [30, 60, 90]\n```\n',
            ),
        },
        {
          label: '折线图',
          icon: '📈',
          run: (c) =>
            c.insert(
              '\n```mermaid\nxychart-beta\n    title "趋势"\n    x-axis ["周一", "周二", "周三", "周四"]\n    y-axis "数值" 0 --> 10\n    line [3, 6, 9, 7]\n```\n',
            ),
        },
        {
          label: '桑基图',
          icon: '🎨',
          run: (c) =>
            c.insert(
              '\n```mermaid\nsankey\n\n原油进口,炼油,504.287\n原油,液体燃料,611.99\n煤炭,固体燃料,75.571\n电网,工业,342.165\n```\n',
            ),
        },
      ],
    },
    {
      label: 'Emoji 图',
      icon: '😀',
      categories: EMOJI_CATEGORIES,
    },
    {
      label: '特殊字符',
      icon: '⊥',
      items: [
        { label: '箭头符号', icon: '→', run: (c: InsertContext) => openPickerFor('箭头符号', c) },
        { label: '装饰符号', icon: '✦', run: (c: InsertContext) => openPickerFor('装饰符号', c) },
        { label: '希腊/数学符号', icon: 'α', run: (c: InsertContext) => openPickerFor('希腊/数学符号', c) },
        { label: '不换行空格', icon: '␣', run: (c: InsertContext) => c.insert('\u00A0') },
        { label: '版权符号', icon: '©', run: (c: InsertContext) => c.insert('©') },
        { label: '注册商标', icon: '®', run: (c: InsertContext) => c.insert('®') },
        { label: '商标', icon: '™', run: (c: InsertContext) => c.insert('™') },
        { label: '破折号', icon: '—', run: (c: InsertContext) => c.insert('——') },
        { label: '省略号', icon: '…', run: (c: InsertContext) => c.insert('…') },
        { label: 'HTML 注释', icon: '💬', run: (c: InsertContext) => c.insert('<!-- 注释内容 -->') },
      ],
    },
    {
      label: '目录 TOC',
      icon: '☰',
      items: [
        { label: '插入自动目录', icon: '☰', run: (c) => c.insert('\n[TOC]\n') },
        { label: '生成静态目录列表', icon: '📋', run: (c) => c.insert(buildStaticToc(c.toc)) },
        { label: '插入目录锚点链接', icon: '⚓', run: (c) => c.wrap('[', '](#anchor)', '标题') },
      ],
    },
    {
      label: '标注 / Badge',
      icon: '🏷',
      items: [
        {
          label: '状态徽章',
          icon: '🛡',
          run: (c) => c.insert('![状态](https://img.shields.io/badge/状态-通过-brightgreen)'),
        },
        {
          label: 'HTML 徽章',
          icon: '🏷',
          run: (c) => c.insert('<img src="https://img.shields.io/badge/version-0.9.0-blue" alt="version" />'),
        },
        { label: '信息提示', icon: 'ℹ', run: (c) => c.insert('> ℹ️ **信息**：这是一条信息提示') },
        { label: '成功提示', icon: '✅', run: (c) => c.insert('> ✅ **成功**：操作已完成') },
        { label: '警告提示', icon: '⚠️', run: (c) => c.insert('> ⚠️ **警告**：请注意潜在风险') },
        { label: '危险提示', icon: '❌', run: (c) => c.insert('> ❌ **危险**：此操作不可撤销') },
      ],
    },
  ];
}

/** 由当前文档 TOC 生成静态嵌套目录列表（Markdown）。 */
export function buildStaticToc(toc: TocItem[]): string {
  if (toc.length === 0) return '\n（文档暂无标题）\n';
  const lines: string[] = [''];
  let prevLevel = 0;
  for (const item of toc) {
    const level = Math.max(1, Math.min(item.level, 6));
    if (prevLevel === 0) {
      lines.push(`${'  '.repeat(level - 1)}- [${item.text}](#${item.anchorId})`);
    } else if (level > prevLevel) {
      lines.push(`${'  '.repeat(level - 1)}- [${item.text}](#${item.anchorId})`);
    } else {
      lines.push(`${'  '.repeat(level - 1)}- [${item.text}](#${item.anchorId})`);
    }
    prevLevel = level;
  }
  lines.push('');
  return lines.join('\n');
}

// ---------------------------------------------------------------------------
// 面板 UI
// ---------------------------------------------------------------------------

/** 当前打开的所有面板（主菜单 + 二级子菜单 + 拾取面板），统一生命周期。 */
let openPanels: HTMLElement[] = [];
const outsideClose = (e: MouseEvent) => {
  const target = e.target as Node;
  if (openPanels.length && !openPanels.some((p) => p.contains(target))) closePanel();
};
const escClose = (e: KeyboardEvent) => {
  if (e.key === 'Escape') closePanel();
};

export function closePanel() {
  openPanels.forEach((p) => p.remove());
  openPanels = [];
  document.removeEventListener('click', outsideClose, true);
  document.removeEventListener('keydown', escClose);
}

/** 注册面板到打开列表并挂到 body（脱离滚动容器，避免被 overflow 裁剪）。 */
function registerPanel(panel: HTMLElement) {
  openPanels.push(panel);
  document.addEventListener('click', outsideClose, true);
  document.addEventListener('keydown', escClose);
  document.body.append(panel);
}

function openPanelAt(anchor: HTMLElement, panel: HTMLElement) {
  closePanel();
  registerPanel(panel);
  const rect = anchor.getBoundingClientRect();
  const pw = panel.offsetWidth;
  panel.style.left = `${Math.max(8, Math.min(rect.left, window.innerWidth - pw - 8))}px`;
  const top = rect.bottom + 4;
  const ph = panel.offsetHeight;
  panel.style.top = `${Math.max(8, Math.min(top, window.innerHeight - ph - 8))}px`;
}

function buildPickerPanel(
  title: string,
  categories: { name: string; chars: string[] }[],
  onPick: (char: string) => void,
): HTMLElement {
  const grid = h('div', { class: 'picker-grid' });
  let current = categories[0]?.name ?? '';
  const renderGrid = () => {
    const cat = categories.find((c) => c.name === current) ?? categories[0];
    grid.replaceChildren();
    for (const ch of cat.chars) {
      grid.append(h('button', { class: 'picker-cell', text: ch, title: ch, onclick: () => onPick(ch) }));
    }
  };
  const chips = h('div', { class: 'picker-chips' });
  for (const cat of categories) {
    chips.append(
      h('button', {
        class: `picker-chip ${cat.name === current ? 'active' : ''}`,
        text: `${cat.name} ${cat.chars.length}`,
        onclick: () => {
          current = cat.name;
          for (const chip of chips.querySelectorAll('.picker-chip')) {
            chip.classList.toggle('active', chip.textContent?.startsWith(cat.name) ?? false);
          }
          renderGrid();
        },
      }),
    );
  }
  renderGrid();
  return h(
    'div',
    { class: 'insert-picker' },
    h('div', { class: 'picker-title', text: title }),
    chips,
    grid,
  );
}

/** 特殊字符子项点击后弹出对应分类的字符面板。 */
function openPickerFor(category: string, ctx: InsertContext) {
  closePanel();
  const cats = CHAR_CATEGORIES.filter((c) => c.name === category);
  if (cats.length === 0) return;
  const panel = buildPickerPanel(category, cats, (ch) => {
    ctx.insert(ch);
    closePanel();
  });
  // 居中偏上定位
  registerPanel(panel);
  panel.style.left = `${Math.max(8, (window.innerWidth - panel.offsetWidth) / 2)}px`;
  panel.style.top = `${Math.max(8, (window.innerHeight - panel.offsetHeight) / 3)}px`;
}

export function buildMainMenu(ctx: InsertContext, entries: MenuEntry[]): HTMLElement {
  const menu = h('div', { class: 'insert-menu' });
  for (const entry of entries) {
    const row = h('button', { class: 'insert-row' });
    // 顶层叶子条目（如代码块语言列表直接作为下拉项）同样走彩色徽标——
    // 此前 iconSpan 只在二级子菜单分支生效，顶层条目永远是灰色纯文本图标
    if (!isPicker(entry) && !isSubMenu(entry)) {
      row.append(iconSpan(entry), h('span', { class: 'insert-label', text: entry.label }));
    } else {
      row.append(h('span', { class: 'insert-icon', text: entry.icon }), h('span', { class: 'insert-label', text: entry.label }));
    }
    if (isPicker(entry)) {
      row.append(h('span', { class: 'insert-arrow', text: '›' }));
      const picker = buildPickerPanel(entry.label, entry.categories, (ch) => {
        ctx.insert(ch);
        closePanel();
      });
      // 与二级子菜单统一：悬浮即展开（无需点击），点击仅兜底；关闭其他飞出面板但保留主菜单
      const openPicker = () => {
        document.querySelectorAll('.insert-submenu, .insert-picker').forEach((o) => {
          if (o !== picker) o.remove();
        });
        openPanels = openPanels.filter((p) => p.isConnected);
        const rect = row.getBoundingClientRect();
        if (!openPanels.includes(picker)) {
          registerPanel(picker);
        }
        picker.style.left = `${Math.max(8, rect.right + 4)}px`;
        picker.style.top = `${Math.max(8, Math.min(rect.top, window.innerHeight - picker.offsetHeight - 8))}px`;
      };
      const detachPicker = () => {
        picker.remove();
        openPanels = openPanels.filter((p) => p !== picker);
      };
      row.addEventListener('mouseenter', () => openPicker());
      row.addEventListener('click', (e) => {
        e.stopPropagation();
        openPicker();
      });
      // 离开行/面板 120ms 后仍未悬停则收起
      row.addEventListener('mouseleave', () => {
        window.setTimeout(() => {
          if (!picker.matches(':hover')) detachPicker();
        }, 120);
      });
      picker.addEventListener('mouseleave', () => {
        window.setTimeout(() => {
          if (!row.matches(':hover') && !picker.matches(':hover')) detachPicker();
        }, 120);
      });
    } else if (isSubMenu(entry)) {
      row.append(h('span', { class: 'insert-arrow', text: '›' }));
      const sub = h('div', { class: 'insert-submenu' });
      for (const item of entry.items) {
        sub.append(
          h('button', {
            class: 'insert-item',
            onclick: (e) => {
              e.stopPropagation();
              item.run(ctx);
              closePanel();
            },
          }),
        );
        const btn = sub.lastElementChild as HTMLElement;
        btn.prepend(iconSpan(item));
        btn.append(h('span', { class: 'insert-label', text: item.label }));
      }
      // 从 DOM 移除子菜单时必须同步清理 openPanels，否则 includes 判定会把
      // 已脱离 DOM 的失效面板误认为仍在展示，导致子菜单无法重新挂载
      const detachSub = () => {
        sub.remove();
        openPanels = openPanels.filter((p) => p !== sub);
      };
      row.addEventListener('mouseenter', () => {
        // 二级子菜单挂到 body 层：主菜单是 overflow-y 滚动容器，挂在内部会被裁剪而无法飞出
        document.querySelectorAll('.insert-submenu, .insert-picker').forEach((o) => o.remove());
        // 清理已被移出 DOM 的失效面板记录，防止 includes 误判
        openPanels = openPanels.filter((p) => p.isConnected);
        const rect = row.getBoundingClientRect();
        const subW = sub.offsetWidth || 240;
        const spaceRight = window.innerWidth - rect.right;
        sub.style.left = spaceRight >= subW + 8 ? `${rect.right}px` : `${rect.left - subW - 8}px`;
        sub.style.top = `${Math.max(8, Math.min(rect.top, window.innerHeight - (sub.offsetHeight || 300) - 8))}px`;
        if (!openPanels.includes(sub)) {
          registerPanel(sub);
        }
      });
      // 鼠标离开行/子菜单 120ms 后仍未悬停则收起
      row.addEventListener('mouseleave', () => {
        window.setTimeout(() => {
          if (!sub.matches(':hover')) detachSub();
        }, 120);
      });
      sub.addEventListener('mouseleave', () => {
        window.setTimeout(() => {
          if (!row.matches(':hover') && !sub.matches(':hover')) detachSub();
        }, 120);
      });
    } else {
      row.addEventListener('click', (e) => {
        e.stopPropagation();
        entry.run(ctx);
        closePanel();
      });
    }
    menu.append(row);
  }
  return menu;
}

/** 构建「＋ 插入 ▾」工具栏按钮。 */
export function buildInsertButton(getCtx: () => InsertContext | null): HTMLElement {  const btn = h('button', {
    class: 'tool-btn insert-btn',
    text: '＋ 插入 ▾',
    title: '插入元素（链接、公式、图表、Emoji…）',
    onclick: (e: MouseEvent) => {
      e.stopPropagation();
      const ctx = getCtx();
      if (!ctx) return;
      const menu = buildMainMenu(ctx, buildInsertMenu());
      const rect = btn.getBoundingClientRect();
      openPanelAt(btn, menu);
      // openPanelAt 已定位；对宽面板向左收拢
      const pw = menu.offsetWidth;
      if (rect.left + pw > window.innerWidth - 8) {
        menu.style.left = `${window.innerWidth - pw - 8}px`;
      }
      void rect;
    },
  });
  return btn;
}

/** 构建通用下拉按钮（如 H/A/列表/代码块/表格 菜单），复用插入菜单的面板体系。 */
export function buildDropdownButton(
  label: string,
  items: LeafItem[],
  getCtx: () => InsertContext | null,
  title?: string,
): HTMLElement {
  const btn = h('button', {
    class: 'tool-btn',
    text: `${label} ▾`,
    title: title ?? label,
    onclick: (e: MouseEvent) => {
      e.stopPropagation();
      const ctx = getCtx();
      if (!ctx) return;
      const menu = buildMainMenu(ctx, items);
      openPanelAt(btn, menu);
    },
  });
  return btn;
}
