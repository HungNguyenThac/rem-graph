import type { HomeLocale } from "../../data";

const REPO_URL = "https://github.com/HungNguyenThac/rem-graph";

export interface ContactFormValues {
  name: string;
  email: string;
  organization: string;
  topic: string;
  message: string;
}

export interface ContactValidationMessages {
  nameRequired: string;
  emailInvalid: string;
  topicRequired: string;
  messageTooShort: string;
}

export interface ContactValidationResult {
  valid: boolean;
  errors: Partial<Record<keyof ContactFormValues, string>>;
}

export interface ContactChannel {
  tag: string;
  title: string;
  desc: string;
  cta: string;
  href: string;
  external?: boolean;
}

export interface ContactPageCopy {
  hero: {
    eyebrow: string;
    title: string;
    subtitle: string;
    primaryCta: { label: string; href: string; external?: boolean };
    secondaryCta: { label: string; href: string; external?: boolean };
  };
  form: {
    eyebrow: string;
    title: string;
    subtitle: string;
    nameLabel: string;
    namePlaceholder: string;
    emailLabel: string;
    emailPlaceholder: string;
    orgLabel: string;
    orgPlaceholder: string;
    topicLabel: string;
    topicPlaceholder: string;
    topics: Array<{ value: string; label: string }>;
    messageLabel: string;
    messagePlaceholder: string;
    submitLabel: string;
    staticNote: string;
    successTitle: string;
    successBody: string;
    successIssueCta: string;
    successSecurityBody: string;
    successSecurityCta: string;
    resetCta: string;
    validation: ContactValidationMessages;
  };
  channels: {
    eyebrow: string;
    title: string;
    subtitle: string;
    items: ContactChannel[];
  };
  cta: {
    eyebrow: string;
    title: string;
    subtitle: string;
    primaryCta: { label: string; href: string };
    secondaryCta: { label: string; href: string };
  };
}

const SIMPLE_EMAIL_RE = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export function validateContactForm(
  values: ContactFormValues,
  messages: ContactValidationMessages,
): ContactValidationResult {
  const errors: Partial<Record<keyof ContactFormValues, string>> = {};
  if (!values.name.trim()) {
    errors.name = messages.nameRequired;
  }
  if (!SIMPLE_EMAIL_RE.test(values.email.trim())) {
    errors.email = messages.emailInvalid;
  }
  if (!values.topic.trim()) {
    errors.topic = messages.topicRequired;
  }
  if (values.message.trim().length < 10) {
    errors.message = messages.messageTooShort;
  }
  return {
    valid: Object.keys(errors).length === 0,
    errors,
  };
}

export const SECURITY_POLICY_URL = `${REPO_URL}/blob/main/SECURITY.md`;

export function buildGitHubIssueHref(values: ContactFormValues): string {
  if (values.topic.trim() === "security-disclosure") {
    return SECURITY_POLICY_URL;
  }
  const title = `[${values.topic || "inquiry"}] ${values.organization.trim() || values.name.trim()}`;
  const lines = [`Name: ${values.name.trim()}`];
  if (values.organization.trim()) {
    lines.push(`Organization: ${values.organization.trim()}`);
  }
  lines.push(`Topic: ${values.topic.trim()}`, "", values.message.trim());
  const params = new URLSearchParams({ title, body: lines.join("\n") });
  return `${REPO_URL}/issues/new?${params.toString()}`;
}

export const CONTACT_PAGE_DATA: Record<HomeLocale, ContactPageCopy> = {
  en: {
    hero: {
      eyebrow: "CONTACT · COMMUNITY & MAINTAINERS",
      title: "Talk to the RemGraph maintainers.",
      subtitle:
        "Deploying Layer-Lens across a multi-agent monorepo, requesting a new tree-sitter extractor, or reporting a bug? Reach the maintainers directly or open a GitHub issue.",
      primaryCta: { label: "Open GitHub Issues", href: `${REPO_URL}/issues`, external: true },
      secondaryCta: { label: "Read Community Guide", href: "/docs/reference/community" },
    },
    form: {
      eyebrow: "DIRECT INQUIRY",
      title: "Send a message to the team",
      subtitle: "Tell us about your repository size, language stack, and coding-agent setup.",
      nameLabel: "Full name *",
      namePlaceholder: "Ada Lovelace",
      emailLabel: "Work or personal email *",
      emailPlaceholder: "ada@example.com",
      orgLabel: "Team or organization",
      orgPlaceholder: "Optional — e.g. Platform Engineering",
      topicLabel: "Topic *",
      topicPlaceholder: "Select a topic",
      topics: [
        { value: "enterprise-layer-lens", label: "Enterprise / Layer-Lens monorepo rollout" },
        { value: "agent-mcp", label: "AI coding agent & MCP integration" },
        { value: "language-extractor", label: "Language extractor or grammar request" },
        { value: "bug-report", label: "Bug report or parser edge case" },
        { value: "security-disclosure", label: "Security disclosure (private via SECURITY.md)" },
      ],
      messageLabel: "How can we help? *",
      messagePlaceholder:
        "Share repository size, primary languages, or the workflow you want to verify...",
      submitLabel: "Validate & Prepare Message",
      staticNote:
        "This documentation site is static and zero-tracking — submitting validates your message locally and prepares a prefilled GitHub issue draft.",
      successTitle: "Message validated and ready",
      successBody:
        "Your inquiry passed client-side validation. Because RemGraph's site runs 100% statically with zero tracking, continue via the prefilled GitHub issue link below so maintainers can respond publicly.",
      successIssueCta: "Open Prefilled GitHub Issue →",
      successSecurityBody:
        "Security reports must not be posted in public GitHub Issues. Follow the private disclosure instructions in SECURITY.md so maintainers can triage safely.",
      successSecurityCta: "Open SECURITY.md Policy →",
      resetCta: "Edit or send another message",
      validation: {
        nameRequired: "Please enter your name.",
        emailInvalid: "Please enter a valid email address.",
        topicRequired: "Please select a topic.",
        messageTooShort: "Please provide at least 10 characters of context.",
      },
    },
    channels: {
      eyebrow: "OPEN-SOURCE CHANNELS",
      title: "Other ways to reach us",
      subtitle: "RemGraph is developed in the open under the MIT license.",
      items: [
        {
          tag: "BUGS & FEATURES",
          title: "GitHub Issues",
          desc: "Report parser edge cases, CLI/MCP bugs, or request new tree-sitter language extractors.",
          cta: "Browse Issues →",
          href: `${REPO_URL}/issues`,
          external: true,
        },
        {
          tag: "COMMUNITY",
          title: "Community & Contributing",
          desc: "Read contribution guidelines, architecture notes, and how to run the local benchmark harness.",
          cta: "Community Docs →",
          href: "/docs/reference/community",
        },
        {
          tag: "SECURITY",
          title: "Security Policy",
          desc: "Review our local-first privacy guarantees and responsible vulnerability reporting process.",
          cta: "Read SECURITY.md →",
          href: `${REPO_URL}/blob/main/SECURITY.md`,
          external: true,
        },
        {
          tag: "SELF-SERVICE",
          title: "Troubleshooting & FAQ",
          desc: "Check common fixes for daemon startup, MCP stdio paths, and Layer-Lens worktree pruning.",
          cta: "Read FAQ →",
          href: "/docs/reference/faq",
        },
      ],
    },
    cta: {
      eyebrow: "TRY REMGRAPH FIRST",
      title: "Install locally in under a minute",
      subtitle:
        "Single MIT binary, zero cloud sign-up, full Layer-Lens & MCP support out of the box.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Explore Enterprise", href: "/enterprise" },
    },
  },

  zh: {
    hero: {
      eyebrow: "联系我们 · 社区与维护者",
      title: "与 RemGraph 维护者直接交流。",
      subtitle:
        "计划在大型多 Agent 单仓中落地 Layer-Lens、希望新增 tree-sitter 语言提取器，或需要反馈缺陷？欢迎通过表单或 GitHub Issues 与我们联系。",
      primaryCta: { label: "打开 GitHub Issues", href: `${REPO_URL}/issues`, external: true },
      secondaryCta: { label: "查看社区指南", href: "/docs/reference/community" },
    },
    form: {
      eyebrow: "直接沟通",
      title: "向维护团队发送消息",
      subtitle: "请简要介绍你的代码库规模、主要语言栈与 AI 编码助手使用场景。",
      nameLabel: "姓名 *",
      namePlaceholder: "张工",
      emailLabel: "联系邮箱 *",
      emailPlaceholder: "dev@example.com",
      orgLabel: "团队或组织",
      orgPlaceholder: "可选——例如 平台工程团队",
      topicLabel: "咨询主题 *",
      topicPlaceholder: "请选择主题",
      topics: [
        { value: "enterprise-layer-lens", label: "团队 / Layer-Lens 单仓部署" },
        { value: "agent-mcp", label: "AI 编码助手与 MCP 集成" },
        { value: "language-extractor", label: "新语言提取器或语法支持" },
        { value: "bug-report", label: "缺陷反馈或解析边界问题" },
        { value: "security-disclosure", label: "安全漏洞披露（按 SECURITY.md 私密通道）" },
      ],
      messageLabel: "请描述你的需求 *",
      messagePlaceholder: "请填写仓库文件规模、语言栈或希望验证的工作流……",
      submitLabel: "校验并生成提交内容",
      staticNote:
        "本站为纯静态零追踪站点——提交后会在浏览器本地校验表单，并为你生成预填的 GitHub Issue 草稿链接。",
      successTitle: "表单校验通过，已准备就绪",
      successBody:
        "你的内容已通过客户端校验。由于 RemGraph 站点 100% 静态部署且零追踪，请点击下方按钮前往预填好的 GitHub Issue 页面，以便维护者及时回复。",
      successIssueCta: "打开预填的 GitHub Issue →",
      successSecurityBody:
        "请勿在公开 GitHub Issue 中披露安全漏洞。请按照 SECURITY.md 中的负责任披露流程私下联系维护者。",
      successSecurityCta: "查看 SECURITY.md 安全策略 →",
      resetCta: "修改或重新填写",
      validation: {
        nameRequired: "请输入你的姓名。",
        emailInvalid: "请输入有效的邮箱地址。",
        topicRequired: "请选择咨询主题。",
        messageTooShort: "请至少输入 10 个字符的详细说明。",
      },
    },
    channels: {
      eyebrow: "开源渠道",
      title: "其他联系与参与方式",
      subtitle: "RemGraph 基于 MIT 协议完全公开开发。",
      items: [
        {
          tag: "缺陷与需求",
          title: "GitHub Issues",
          desc: "提交解析边界问题、CLI/MCP 缺陷，或申请新的 tree-sitter 语言提取器。",
          cta: "查看 Issues →",
          href: `${REPO_URL}/issues`,
          external: true,
        },
        {
          tag: "开源社区",
          title: "社区与贡献指南",
          desc: "了解代码贡献规范、架构文档以及如何在本机运行基准测试套件。",
          cta: "阅读社区文档 →",
          href: "/docs/reference/community",
        },
        {
          tag: "安全合规",
          title: "安全策略",
          desc: "查阅本机优先隐私承诺与负责任的安全漏洞披露流程。",
          cta: "阅读 SECURITY.md →",
          href: `${REPO_URL}/blob/main/SECURITY.md`,
          external: true,
        },
        {
          tag: "自助排查",
          title: "常见问题与故障排查",
          desc: "快速定位守护进程启动、MCP stdio 路径与 Layer-Lens 工作树清理问题。",
          cta: "查看 FAQ →",
          href: "/docs/reference/faq",
        },
      ],
    },
    cta: {
      eyebrow: "先在本机试用",
      title: "一分钟内完成本机安装",
      subtitle: "单一 MIT 二进制，无需注册云账号，开箱即用 Layer-Lens 与 MCP。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "了解企业方案", href: "/enterprise" },
    },
  },

  vi: {
    hero: {
      eyebrow: "LIÊN HỆ · CỘNG ĐỒNG & NHÓM BẢO TRÌ",
      title: "Trao đổi với nhóm bảo trì RemGraph.",
      subtitle:
        "Triển khai Layer-Lens cho monorepo đa agent, đề xuất bộ trích xuất tree-sitter mới hoặc báo lỗi? Hãy gửi thông tin trực tiếp hoặc mở GitHub issue.",
      primaryCta: { label: "Mở GitHub Issues", href: `${REPO_URL}/issues`, external: true },
      secondaryCta: { label: "Xem hướng dẫn cộng đồng", href: "/docs/reference/community" },
    },
    form: {
      eyebrow: "GỬI YÊU CẦU",
      title: "Gửi tin nhắn cho nhóm phát triển",
      subtitle:
        "Chia sẻ quy mô kho mã, ngôn ngữ sử dụng và mô hình AI coding agent của đội ngũ bạn.",
      nameLabel: "Họ và tên *",
      namePlaceholder: "Nguyễn Văn A",
      emailLabel: "Email liên hệ *",
      emailPlaceholder: "dev@example.com",
      orgLabel: "Đội ngũ hoặc tổ chức",
      orgPlaceholder: "Tùy chọn — ví dụ Platform Engineering",
      topicLabel: "Chủ đề *",
      topicPlaceholder: "Chọn một chủ đề",
      topics: [
        {
          value: "enterprise-layer-lens",
          label: "Triển khai Enterprise / Layer-Lens cho monorepo",
        },
        { value: "agent-mcp", label: "Tích hợp AI coding agent & MCP" },
        { value: "language-extractor", label: "Yêu cầu bộ trích xuất ngôn ngữ mới" },
        { value: "bug-report", label: "Báo lỗi hoặc trường hợp biên parser" },
        {
          value: "security-disclosure",
          label: "Báo cáo lỗ hổng bảo mật (kênh riêng qua SECURITY.md)",
        },
      ],
      messageLabel: "Chúng tôi có thể hỗ trợ gì? *",
      messagePlaceholder:
        "Mô tả quy mô kho mã, ngôn ngữ chính hoặc quy trình bạn muốn kiểm chứng...",
      submitLabel: "Kiểm tra & Chuẩn bị nội dung",
      staticNote:
        "Trang tài liệu này chạy tĩnh hoàn toàn và không theo dõi — nút gửi sẽ kiểm tra hợp lệ cục bộ và tạo liên kết nháp GitHub Issue điền sẵn.",
      successTitle: "Nội dung đã hợp lệ và sẵn sàng",
      successBody:
        "Yêu cầu của bạn đã qua kiểm tra hợp lệ phía trình duyệt. Vì trang RemGraph chạy tĩnh 100% không theo dõi, hãy tiếp tục qua liên kết GitHub Issue điền sẵn bên dưới để nhóm bảo trì phản hồi.",
      successIssueCta: "Mở GitHub Issue đã điền sẵn →",
      successSecurityBody:
        "Không đăng chi tiết lỗ hổng bảo mật lên GitHub Issue công khai. Vui lòng làm theo hướng dẫn báo cáo riêng tư trong SECURITY.md để nhóm bảo trì xử lý an toàn.",
      successSecurityCta: "Mở chính sách SECURITY.md →",
      resetCta: "Chỉnh sửa hoặc gửi tin nhắn khác",
      validation: {
        nameRequired: "Vui lòng nhập họ và tên.",
        emailInvalid: "Vui lòng nhập địa chỉ email hợp lệ.",
        topicRequired: "Vui lòng chọn một chủ đề.",
        messageTooShort: "Vui lòng nhập ít nhất 10 ký tự mô tả.",
      },
    },
    channels: {
      eyebrow: "KÊNH MÃ NGUỒN MỞ",
      title: "Các cách kết nối khác",
      subtitle: "RemGraph được phát triển công khai theo giấy phép MIT.",
      items: [
        {
          tag: "LỖI & TÍNH NĂNG",
          title: "GitHub Issues",
          desc: "Báo cáo trường hợp biên parser, lỗi CLI/MCP hoặc đề xuất hỗ trợ ngôn ngữ tree-sitter mới.",
          cta: "Xem Issues →",
          href: `${REPO_URL}/issues`,
          external: true,
        },
        {
          tag: "CỘNG ĐỒNG",
          title: "Cộng đồng & Đóng góp",
          desc: "Đọc hướng dẫn đóng góp, tài liệu kiến trúc và cách chạy bộ benchmark cục bộ.",
          cta: "Tài liệu cộng đồng →",
          href: "/docs/reference/community",
        },
        {
          tag: "BẢO MẬT",
          title: "Chính sách bảo mật",
          desc: "Xem cam kết quyền riêng tư cục bộ và quy trình báo cáo lỗ hổng có trách nhiệm.",
          cta: "Đọc SECURITY.md →",
          href: `${REPO_URL}/blob/main/SECURITY.md`,
          external: true,
        },
        {
          tag: "TỰ TRA CỨU",
          title: "Xử lý sự cố & FAQ",
          desc: "Kiểm tra các cách khắc phục nhanh cho daemon, đường dẫn MCP stdio và dọn dẹp Layer-Lens.",
          cta: "Xem FAQ →",
          href: "/docs/reference/faq",
        },
      ],
    },
    cta: {
      eyebrow: "DÙNG THỬ REMGRAPH NGAY",
      title: "Cài đặt cục bộ trong chưa đầy một phút",
      subtitle: "Một tệp nhị phân MIT, không cần đăng ký đám mây, sẵn sàng Layer-Lens & MCP.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Khám phá Enterprise", href: "/enterprise" },
    },
  },
};
