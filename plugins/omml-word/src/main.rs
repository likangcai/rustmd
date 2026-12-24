// omml_word 插件：LaTeX 数学公式 → Word 原生可编辑 OMML（基础子集转换器）。
// 契约：--input <latex 文件> --output-dir <目录>，输出 <输入名>.xml（m:oMath）。
// 覆盖基础子集：分数、上下标、根号、希腊字母、常用运算符与括号组；
// 不支持的命令原样保留为文本 run，保证公式不丢内容、可继续手工编辑。
// 错误写 stderr，单次调用即退出。
use std::path::PathBuf;

/// 希腊字母与常用符号映射（LaTeX 命令 → Unicode 字符）。
const SYMBOLS: &[(&str, &str)] = &[
    ("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"),
    ("epsilon", "ε"), ("varepsilon", "ε"), ("zeta", "ζ"), ("eta", "η"),
    ("theta", "θ"), ("iota", "ι"), ("kappa", "κ"), ("lambda", "λ"),
    ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"), ("pi", "π"), ("rho", "ρ"),
    ("sigma", "σ"), ("tau", "τ"), ("upsilon", "υ"), ("phi", "φ"),
    ("varphi", "φ"), ("chi", "χ"), ("psi", "ψ"), ("omega", "ω"),
    ("Gamma", "Γ"), ("Delta", "Δ"), ("Theta", "Θ"), ("Lambda", "Λ"),
    ("Pi", "Π"), ("Sigma", "Σ"), ("Phi", "Φ"), ("Psi", "Ψ"), ("Omega", "Ω"),
    ("times", "×"), ("cdot", "⋅"), ("div", "÷"), ("pm", "±"), ("mp", "∓"),
    ("leq", "≤"), ("geq", "≥"), ("neq", "≠"), ("approx", "≈"), ("equiv", "≡"),
    ("infty", "∞"), ("rightarrow", "→"), ("leftarrow", "←"), ("Rightarrow", "⇒"),
    ("in", "∈"), ("notin", "∉"), ("subset", "⊂"), ("subseteq", "⊆"),
    ("cup", "∪"), ("cap", "∩"), ("sum", "∑"), ("prod", "∏"),
    ("int", "∫"), ("partial", "∂"), ("nabla", "∇"), ("emptyset", "∅"),
    ("forall", "∀"), ("exists", "∃"), ("neg", "¬"), ("ldots", "…"),
    ("prime", "′"), ("degree", "°"), ("angle", "∠"), ("perp", "⊥"),
    ("parallel", "∥"), ("sim", "∼"), ("propto", "∝"), ("star", "⋆"),
    ("circ", "∘"), ("bullet", "∙"), ("oplus", "⊕"), ("otimes", "⊗"),
];

fn symbol_of(cmd: &str) -> Option<&'static str> {
    SYMBOLS.iter().find(|(k, _)| *k == cmd).map(|(_, v)| *v)
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// 解析后的公式节点树。
#[derive(Debug, Clone, PartialEq)]
enum Node {
    Run(String),
    Row(Vec<Node>),
    Frac(Box<Node>, Box<Node>),
    Sup(Box<Node>, Box<Node>),
    Sub(Box<Node>, Box<Node>),
    Rad(Box<Node>),
}

impl Node {
    fn row_if(nodes: Vec<Node>) -> Node {
        match nodes.len() {
            0 => Node::Run(String::new()),
            1 => nodes.into_iter().next().unwrap(),
            _ => Node::Row(nodes),
        }
    }
}

struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self { src: src.as_bytes(), pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    /// 解析到输入结束（或右花括号，由调用方消费）。
    fn parse_items(&mut self, depth: usize) -> Result<Vec<Node>, String> {
        if depth > 32 {
            return Err("公式嵌套过深".into());
        }
        let mut items = Vec::new();
        loop {
            self.skip_ws();
            let c = match self.peek() {
                None | Some(b'}') => break,
                Some(c) => c,
            };
            match c {
                b'{' => {
                    self.bump();
                    let inner = Node::row_if(self.parse_items(depth + 1)?);
                    self.expect_close()?;
                    items.push(inner);
                }
                b'}' => break,
                b'\\' => {
                    self.bump();
                    items.push(self.parse_command(depth + 1)?);
                }
                b'^' | b'_' => {
                    self.bump();
                    let script = self.parse_group(depth + 1)?;
                    let base = items.pop().unwrap_or(Node::Run(String::new()));
                    items.push(if c == b'^' { Node::Sup(Box::new(base), Box::new(script)) } else { Node::Sub(Box::new(base), Box::new(script)) });
                }
                _ => {
                    // 逐字符收集普通文本 run
                    let start = self.pos;
                    while matches!(self.peek(), Some(c) if !c.is_ascii_whitespace() && c != b'{' && c != b'}' && c != b'\\' && c != b'^' && c != b'_') {
                        self.bump();
                    }
                    if self.pos == start {
                        self.bump(); // 空白外的单字节兜底，防死循环
                    }
                    let text = String::from_utf8_lossy(&self.src[start..self.pos]).into_owned();
                    items.push(Node::Run(text));
                }
            }
        }
        Ok(items)
    }

    fn expect_close(&mut self) -> Result<(), String> {
        if self.peek() == Some(b'}') {
            self.bump();
            Ok(())
        } else {
            Err("公式括号不匹配：缺少 }".into())
        }
    }

    /// 解析 {…} 分组；单个字符可省略花括号（如 x^2）。
    fn parse_group(&mut self, depth: usize) -> Result<Node, String> {
        self.skip_ws();
        if self.peek() == Some(b'{') {
            self.bump();
            let inner = Node::row_if(self.parse_items(depth)?);
            self.expect_close()?;
            Ok(inner)
        } else if let Some(c) = self.bump() {
            Ok(Node::Run((c as char).to_string()))
        } else {
            Err("公式在期待参数处结束".into())
        }
    }

    fn parse_command(&mut self, depth: usize) -> Result<Node, String> {
        // 读命令名（字母序列）
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
            self.pos += 1;
        }
        let name = String::from_utf8_lossy(&self.src[start..self.pos]).into_owned();
        match name.as_str() {
            "frac" => {
                let num = self.parse_group(depth)?;
                let den = self.parse_group(depth)?;
                Ok(Node::Frac(Box::new(num), Box::new(den)))
            }
            "sqrt" => {
                self.skip_ws();
                if self.peek() == Some(b'[') {
                    // 带次数的根号：跳过 [n]，按平方根渲染（子集简化）
                    while let Some(c) = self.bump() {
                        if c == b']' {
                            break;
                        }
                    }
                }
                let inner = self.parse_group(depth)?;
                Ok(Node::Rad(Box::new(inner)))
            }
            "text" | "mathrm" | "operatorname" => {
                self.skip_ws();
                if self.peek() == Some(b'{') {
                    self.bump();
                    let start = self.pos;
                    while let Some(c) = self.peek() {
                        if c == b'}' {
                            break;
                        }
                        self.bump();
                    }
                    let text = String::from_utf8_lossy(&self.src[start..self.pos]).into_owned();
                    self.expect_close()?;
                    Ok(Node::Run(text))
                } else {
                    Ok(Node::Run(name))
                }
            }
            "left" | "right" | "big" | "Big" => {
                // 后随定界符按普通符号输出
                self.skip_ws();
                if let Some(c) = self.bump() {
                    let ch = match c {
                        b'.' => String::new(),
                        _ => (c as char).to_string(),
                    };
                    Ok(Node::Run(ch))
                } else {
                    Ok(Node::Run(String::new()))
                }
            }
            "," | ";" | ":" | "!" | "quad" | "qquad" => Ok(Node::Run(" ".into())),
            "\\" => Ok(Node::Run(" ".into())),
            _ => {
                if let Some(sym) = symbol_of(&name) {
                    Ok(Node::Run(sym.into()))
                } else {
                    // 未知命令：原样保留，保证内容不丢
                    Ok(Node::Run(format!("\\{name}")))
                }
            }
        }
    }
}

fn render(node: &Node, out: &mut String) {
    match node {
        Node::Run(text) => out.push_str(&format!("<m:r><m:t>{}</m:t></m:r>", escape_xml(text))),
        Node::Row(items) => {
            for item in items {
                render(item, out);
            }
        }
        Node::Frac(num, den) => {
            out.push_str("<m:f><m:num>");
            render(num, out);
            out.push_str("</m:num><m:den>");
            render(den, out);
            out.push_str("</m:den></m:f>");
        }
        Node::Sup(base, sup) => {
            out.push_str("<m:sSup><m:e>");
            render(base, out);
            out.push_str("</m:e><m:sup>");
            render(sup, out);
            out.push_str("</m:sup></m:sSup>");
        }
        Node::Sub(base, sub) => {
            out.push_str("<m:sSub><m:e>");
            render(base, out);
            out.push_str("</m:e><m:sub>");
            render(sub, out);
            out.push_str("</m:sub></m:sSub>");
        }
        Node::Rad(inner) => {
            out.push_str("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>");
            render(inner, out);
            out.push_str("</m:e></m:rad>");
        }
    }
}

/// LaTeX 数学串 → OMML `<m:oMath>` XML。
pub fn latex_to_omml(latex: &str) -> Result<String, String> {
    let mut parser = Parser::new(latex);
    let items = parser.parse_items(0)?;
    if parser.pos < parser.src.len() {
        return Err("公式括号不匹配：多余的花括号".into());
    }
    let mut body = String::new();
    render(&Node::row_if(items), &mut body);
    Ok(format!(
        "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">{body}</m:oMath>"
    ))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input: Option<String> = None;
    let mut output_dir: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--input" => input = args.get(i + 1).cloned(),
            "--output-dir" => output_dir = args.get(i + 1).cloned(),
            _ => {}
        }
        i += 1;
    }

    let result = (|| -> Result<String, String> {
        let input = input.ok_or("缺少 --input 参数")?;
        let output_dir = output_dir.ok_or("缺少 --output-dir 参数")?;
        let latex = std::fs::read_to_string(&input).map_err(|e| format!("读取输入失败: {e}"))?;
        let omml = latex_to_omml(&latex)?;
        let stem = std::path::Path::new(&input)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "formula".into());
        let out_path = PathBuf::from(&output_dir).join(format!("{stem}.xml"));
        std::fs::write(&out_path, &omml).map_err(|e| format!("写出结果失败: {e}"))?;
        Ok(out_path.to_string_lossy().into_owned())
    })();

    match result {
        Ok(path) => println!("{path}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_fraction_superscript_and_symbols() {
        let omml = latex_to_omml(r"\frac{a+b}{2} \times x^2 \alpha").unwrap();
        assert!(omml.contains("<m:f>"));
        assert!(omml.contains("<m:sSup>"));
        assert!(omml.contains("<m:t>α</m:t>"));
        assert!(omml.contains("<m:t>×</m:t>"));
        assert!(omml.starts_with("<m:oMath"));
    }

    #[test]
    fn converts_subscript_sqrt_and_nested_groups() {
        let omml = latex_to_omml(r"a_1 + \sqrt{x+1}").unwrap();
        assert!(omml.contains("<m:sSub>"));
        assert!(omml.contains("<m:rad>"));
        // 嵌套分组：sqrt 内的 x+1 应为完整 run
        assert!(omml.contains("<m:t>x+1</m:t>"));
    }

    #[test]
    fn single_char_script_without_braces() {
        let omml = latex_to_omml("x^2").unwrap();
        assert_eq!(
            omml,
            "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:sSup><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath>"
        );
    }

    #[test]
    fn unknown_command_preserved_as_text() {
        let omml = latex_to_omml(r"\unknowncmd x").unwrap();
        assert!(omml.contains("\\unknowncmd"), "未知命令应原样保留: {omml}");
    }

    #[test]
    fn unbalanced_braces_are_rejected() {
        assert!(latex_to_omml("{a").is_err());
        assert!(latex_to_omml("a}").is_err());
    }

    #[test]
    fn xml_is_escaped() {
        let omml = latex_to_omml("a<b").unwrap();
        assert!(omml.contains("&lt;"));
        assert!(!omml.contains("a<b"));
    }
}
