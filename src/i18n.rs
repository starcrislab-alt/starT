#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ko,
    En,
    Ja,
    Zh,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

impl Lang {
    pub fn detect_system() -> Self {
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        let primary = lang_id & 0x03FF;
        match primary {
            0x12 => Lang::Ko,
            0x11 => Lang::Ja,
            0x04 => Lang::Zh,
            _ => Lang::En,
        }
    }

    pub fn from_config(code: &str) -> Self {
        match code.trim().to_ascii_lowercase().as_str() {
            "ko" => Lang::Ko,
            "en" => Lang::En,
            "ja" => Lang::Ja,
            "zh" => Lang::Zh,
            _ => Self::detect_system(),
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Lang::Ko => "KR",
            Lang::En => "EN",
            Lang::Ja => "JP",
            Lang::Zh => "CN",
        }
    }

    pub fn ui_font_name(self) -> &'static str {
        match self {
            Lang::Ko => "Malgun Gothic",
            Lang::En => "Segoe UI",
            Lang::Ja => "Meiryo UI",
            Lang::Zh => "Microsoft YaHei UI",
        }
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Lang::Ko => &STR_KO,
            Lang::En => &STR_EN,
            Lang::Ja => &STR_JA,
            Lang::Zh => &STR_ZH,
        }
    }
}

pub struct Strings {
    // Main window
    pub app_title: &'static str,
    pub btn_sessions: &'static str,
    pub btn_reconnect: &'static str,
    pub btn_log: &'static str,
    pub btn_copy: &'static str,
    pub btn_paste: &'static str,
    pub btn_font: &'static str,
    pub status_ready: &'static str,
    pub status_copied_fmt_suffix: &'static str,
    pub status_log_started: &'static str,
    pub status_log_stopped: &'static str,
    pub err_log_create: &'static str,

    // Welcome screen
    pub welcome_title: &'static str,
    pub welcome_line1: &'static str,
    pub welcome_line2: &'static str,
    pub welcome_line3: &'static str,
    pub welcome_line4: &'static str,
    pub welcome_line5: &'static str,

    // Context menu
    pub ctx_copy: &'static str,
    pub ctx_paste: &'static str,
    pub ctx_log_start: &'static str,
    pub ctx_log_stop: &'static str,
    pub ctx_clear: &'static str,
    pub ctx_reconnect: &'static str,
    pub ctx_new_conn: &'static str,
    pub ctx_font: &'static str,
    pub ctx_language: &'static str,
    pub lang_auto: &'static str,

    // Font Settings Dialog
    pub font_dlg_title: &'static str,
    pub font_lbl_family: &'static str,
    pub font_lbl_size: &'static str,
    pub font_chk_all: &'static str,
    pub font_lbl_preview: &'static str,
    pub font_btn_ok: &'static str,
    pub font_btn_reset: &'static str,

    // Connect / Session Manager Dialog
    pub dlg_title: &'static str,
    pub dlg_saved_sessions: &'static str,
    pub dlg_btn_new: &'static str,
    pub dlg_btn_dup: &'static str,
    pub dlg_btn_del: &'static str,
    pub dlg_dup_suffix: &'static str,
    pub dlg_conn_settings: &'static str,
    pub dlg_lbl_name: &'static str,
    pub dlg_lbl_proto: &'static str,
    pub dlg_lbl_host: &'static str,
    pub dlg_lbl_port: &'static str,
    pub dlg_lbl_user: &'static str,
    pub dlg_lbl_auth: &'static str,
    pub dlg_auth_pw: &'static str,
    pub dlg_auth_key: &'static str,
    pub dlg_lbl_pass: &'static str,
    pub dlg_chk_savepass: &'static str,
    pub dlg_lbl_keyfile: &'static str,
    pub dlg_btn_browse: &'static str,
    pub dlg_chk_keepalive: &'static str,
    pub dlg_lbl_secs: &'static str,
    pub dlg_chk_autolog: &'static str,
    pub dlg_lbl_logdir: &'static str,
    pub dlg_btn_save: &'static str,
    pub dlg_btn_connect: &'static str,
    pub dlg_btn_cancel: &'static str,
    pub dlg_alert_title: &'static str,
    pub dlg_alert_host_connect: &'static str,
    pub dlg_alert_host_save: &'static str,
    pub dlg_alert_key_required: &'static str,
    pub browse_key_title: &'static str,
}

static STR_KO: Strings = Strings {
    app_title: "StarT - Linux 터미널 (SSH / Telnet)",
    btn_sessions: "세션",
    btn_reconnect: "재접속",
    btn_log: "로그",
    btn_copy: "복사",
    btn_paste: "붙여넣기",
    btn_font: "글꼴",
    status_ready: "준비됨 — Ctrl+N 으로 새 SSH 또는 Telnet 세션에 접속하세요.",
    status_copied_fmt_suffix: "자 복사됨",
    status_log_started: "로그 기록 시작",
    status_log_stopped: "로그 기록 중지됨",
    err_log_create: "로그 파일 생성 실패",

    welcome_title: "StarT  —  Fast Native Linux Terminal",
    welcome_line1: "Ctrl + N  /  [+] 버튼 :  새 SSH / Telnet 접속 및 세션 관리",
    welcome_line2: "Ctrl + Tab  /  Ctrl + W :  멀티 탭 전환 및 탭 닫기",
    welcome_line3: "Ctrl + Shift + C / V  (또는 우클릭) :  복사 / 붙여넣기",
    welcome_line4: "Ctrl + Shift + L :  세션 출력 로그 파일 기록 시작 / 중지",
    welcome_line5: "Ctrl + '+' / '-'  (또는 Ctrl + 휠) :  글꼴 크기 확대 / 축소",

    ctx_copy: "복사 (Ctrl+Shift+C)",
    ctx_paste: "붙여넣기 (Ctrl+Shift+V)",
    ctx_log_start: "세션 로그 시작 (Ctrl+Shift+L)",
    ctx_log_stop: "세션 로그 중지 (Ctrl+Shift+L)",
    ctx_clear: "화면 및 버퍼 지우기 (Ctrl+Shift+K)",
    ctx_reconnect: "현재 탭 재접속 (Ctrl+Shift+R)",
    ctx_new_conn: "새 접속 / 세션 관리 (Ctrl+N)",
    ctx_font: "글꼴 및 크기 설정...",
    ctx_language: "언어 / Language",
    lang_auto: "시스템 자동 (Auto)",

    font_dlg_title: "글꼴 및 크기 설정",
    font_lbl_family: "터미널 글꼴",
    font_lbl_size: "크기 (pt)",
    font_chk_all: "고정폭 외 모든 시스템 글꼴 표시",
    font_lbl_preview: "미리보기",
    font_btn_ok: "확인",
    font_btn_reset: "기본값",

    dlg_title: "StarT - 세션 관리 및 새 접속",
    dlg_saved_sessions: "저장된 세션 (더블클릭 접속)",
    dlg_btn_new: "+ 새 세션",
    dlg_btn_dup: "복제",
    dlg_btn_del: "삭제",
    dlg_dup_suffix: " (복사)",
    dlg_conn_settings: "연결 설정",
    dlg_lbl_name: "세션 이름",
    dlg_lbl_proto: "프로토콜",
    dlg_lbl_host: "호스트 / IP",
    dlg_lbl_port: "포트",
    dlg_lbl_user: "사용자명",
    dlg_lbl_auth: "SSH 인증",
    dlg_auth_pw: "비밀번호 (Password)",
    dlg_auth_key: "개인키 파일 (PEM / OpenSSH / PPK)",
    dlg_lbl_pass: "비밀번호/암호",
    dlg_chk_savepass: "비밀번호 안전 저장 (Windows DPAPI 암호화)",
    dlg_lbl_keyfile: "키 파일(.pem)",
    dlg_btn_browse: "찾아보기",
    dlg_chk_keepalive: "터미널 유지신호 전송 (Keepalive)",
    dlg_lbl_secs: "초",
    dlg_chk_autolog: "접속 시 자동으로 세션 로그 파일 기록",
    dlg_lbl_logdir: "로그 폴더",
    dlg_btn_save: "프로필 저장",
    dlg_btn_connect: "접속 (Enter)",
    dlg_btn_cancel: "취소",
    dlg_alert_title: "입력 확인",
    dlg_alert_host_connect: "접속할 호스트 주소(IP 또는 도메인)를 입력해 주세요.",
    dlg_alert_host_save: "저장할 호스트 주소를 먼저 입력해 주세요.",
    dlg_alert_key_required: "SSH 개인키 파일 경로를 선택해 주세요.",
    browse_key_title: "SSH 개인키 파일 선택 (.pem / .ppk / OpenSSH)",
};

static STR_EN: Strings = Strings {
    app_title: "StarT - Linux Terminal (SSH / Telnet)",
    btn_sessions: "Sessions",
    btn_reconnect: "Reconnect",
    btn_log: "Log",
    btn_copy: "Copy",
    btn_paste: "Paste",
    btn_font: "Font",
    status_ready: "Ready — Press Ctrl+N to connect via SSH or Telnet.",
    status_copied_fmt_suffix: " chars copied",
    status_log_started: "Logging started",
    status_log_stopped: "Logging stopped",
    err_log_create: "Failed to create log file",

    welcome_title: "StarT  —  Fast Native Linux Terminal",
    welcome_line1: "Ctrl + N  /  [+] Button :  New SSH / Telnet Connection & Sessions",
    welcome_line2: "Ctrl + Tab  /  Ctrl + W :  Switch Tabs & Close Current Tab",
    welcome_line3: "Ctrl + Shift + C / V  (or Right-Click) :  Copy / Paste",
    welcome_line4: "Ctrl + Shift + L :  Start / Stop Session Output Logging",
    welcome_line5: "Ctrl + '+' / '-'  (or Ctrl + Wheel) :  Zoom Font Size",

    ctx_copy: "Copy (Ctrl+Shift+C)",
    ctx_paste: "Paste (Ctrl+Shift+V)",
    ctx_log_start: "Start Session Log (Ctrl+Shift+L)",
    ctx_log_stop: "Stop Session Log (Ctrl+Shift+L)",
    ctx_clear: "Clear Screen & Scrollback (Ctrl+Shift+K)",
    ctx_reconnect: "Reconnect Tab (Ctrl+Shift+R)",
    ctx_new_conn: "New Connection / Sessions (Ctrl+N)",
    ctx_font: "Font & Size...",
    ctx_language: "Language",
    lang_auto: "System Default (Auto)",

    font_dlg_title: "Font & Size Settings",
    font_lbl_family: "Terminal Font",
    font_lbl_size: "Size (pt)",
    font_chk_all: "Show all system fonts (not only monospace)",
    font_lbl_preview: "Preview",
    font_btn_ok: "OK",
    font_btn_reset: "Default",

    dlg_title: "StarT - Session Manager & Connect",
    dlg_saved_sessions: "Saved Sessions (Double-click)",
    dlg_btn_new: "+ New",
    dlg_btn_dup: "Clone",
    dlg_btn_del: "Delete",
    dlg_dup_suffix: " (Copy)",
    dlg_conn_settings: "Connection Settings",
    dlg_lbl_name: "Session Name",
    dlg_lbl_proto: "Protocol",
    dlg_lbl_host: "Host / IP",
    dlg_lbl_port: "Port",
    dlg_lbl_user: "Username",
    dlg_lbl_auth: "SSH Auth",
    dlg_auth_pw: "Password",
    dlg_auth_key: "Private Key (PEM / OpenSSH / PPK)",
    dlg_lbl_pass: "Pass / Phrase",
    dlg_chk_savepass: "Save password securely (Windows DPAPI)",
    dlg_lbl_keyfile: "Key File (.pem)",
    dlg_btn_browse: "Browse",
    dlg_chk_keepalive: "Send Keepalive Signal",
    dlg_lbl_secs: "sec",
    dlg_chk_autolog: "Automatically record session log on connect",
    dlg_lbl_logdir: "Log Folder",
    dlg_btn_save: "Save Profile",
    dlg_btn_connect: "Connect (Enter)",
    dlg_btn_cancel: "Cancel",
    dlg_alert_title: "Input Required",
    dlg_alert_host_connect: "Please enter a host address (IP or domain).",
    dlg_alert_host_save: "Please enter a host address before saving.",
    dlg_alert_key_required: "Please select an SSH private key file.",
    browse_key_title: "Select SSH Private Key (.pem / .ppk / OpenSSH)",
};

static STR_JA: Strings = Strings {
    app_title: "StarT - Linux ターミナル (SSH / Telnet)",
    btn_sessions: "セッション",
    btn_reconnect: "再接続",
    btn_log: "ログ",
    btn_copy: "コピー",
    btn_paste: "貼付",
    btn_font: "フォント",
    status_ready: "準備完了 — Ctrl+N で SSH または Telnet に接続します。",
    status_copied_fmt_suffix: "文字コピーしました",
    status_log_started: "ログ記録開始",
    status_log_stopped: "ログ記録停止",
    err_log_create: "ログファイル作成失敗",

    welcome_title: "StarT  —  Fast Native Linux Terminal",
    welcome_line1: "Ctrl + N  /  [+] ボタン :  新規 SSH / Telnet 接続・セッション管理",
    welcome_line2: "Ctrl + Tab  /  Ctrl + W :  タブ切替・現在のタブを閉じる",
    welcome_line3: "Ctrl + Shift + C / V  (または右クリック) :  コピー / 貼り付け",
    welcome_line4: "Ctrl + Shift + L :  セッションログ記録の開始 / 停止",
    welcome_line5: "Ctrl + '+' / '-'  (または Ctrl + ホイール) :  フォントサイズ変更",

    ctx_copy: "コピー (Ctrl+Shift+C)",
    ctx_paste: "貼り付け (Ctrl+Shift+V)",
    ctx_log_start: "ログ記録開始 (Ctrl+Shift+L)",
    ctx_log_stop: "ログ記録停止 (Ctrl+Shift+L)",
    ctx_clear: "画面と履歴をクリア (Ctrl+Shift+K)",
    ctx_reconnect: "現在のタブを再接続 (Ctrl+Shift+R)",
    ctx_new_conn: "新規接続 / セッション管理 (Ctrl+N)",
    ctx_font: "フォントとサイズ設定...",
    ctx_language: "言語 / Language",
    lang_auto: "システム自動 (Auto)",

    font_dlg_title: "フォントとサイズ設定",
    font_lbl_family: "ターミナルフォント",
    font_lbl_size: "サイズ (pt)",
    font_chk_all: "等幅以外のシステムフォントも表示",
    font_lbl_preview: "プレビュー",
    font_btn_ok: "OK",
    font_btn_reset: "初期値",

    dlg_title: "StarT - セッション管理と新規接続",
    dlg_saved_sessions: "保存済みセッション (ダブルクリック)",
    dlg_btn_new: "+ 新規",
    dlg_btn_dup: "複製",
    dlg_btn_del: "削除",
    dlg_dup_suffix: " (コピー)",
    dlg_conn_settings: "接続設定",
    dlg_lbl_name: "セッション名",
    dlg_lbl_proto: "プロトコル",
    dlg_lbl_host: "ホスト / IP",
    dlg_lbl_port: "ポート",
    dlg_lbl_user: "ユーザー名",
    dlg_lbl_auth: "SSH 認証",
    dlg_auth_pw: "パスワード (Password)",
    dlg_auth_key: "秘密鍵ファイル (PEM / OpenSSH / PPK)",
    dlg_lbl_pass: "パスワード/パス",
    dlg_chk_savepass: "パスワードを安全に保存 (Windows DPAPI)",
    dlg_lbl_keyfile: "鍵ファイル",
    dlg_btn_browse: "参照",
    dlg_chk_keepalive: "接続維持信号を送信 (Keepalive)",
    dlg_lbl_secs: "秒",
    dlg_chk_autolog: "接続時にセッションログを自動記録",
    dlg_lbl_logdir: "ログフォルダ",
    dlg_btn_save: "プロファイル保存",
    dlg_btn_connect: "接続 (Enter)",
    dlg_btn_cancel: "キャンセル",
    dlg_alert_title: "入力確認",
    dlg_alert_host_connect: "接続先のホスト名またはIPアドレスを入力してください。",
    dlg_alert_host_save: "保存するホスト名またはIPアドレスを入力してください。",
    dlg_alert_key_required: "SSH 秘密鍵ファイルを選択してください。",
    browse_key_title: "SSH 秘密鍵ファイルを選択 (.pem / .ppk / OpenSSH)",
};

static STR_ZH: Strings = Strings {
    app_title: "StarT - Linux 终端 (SSH / Telnet)",
    btn_sessions: "会话",
    btn_reconnect: "重连",
    btn_log: "日志",
    btn_copy: "复制",
    btn_paste: "粘贴",
    btn_font: "字体",
    status_ready: "就绪 — 按 Ctrl+N 连接 SSH 或 Telnet 会话。",
    status_copied_fmt_suffix: " 字符已复制",
    status_log_started: "开始记录日志",
    status_log_stopped: "已停止记录日志",
    err_log_create: "创建日志文件失败",

    welcome_title: "StarT  —  Fast Native Linux Terminal",
    welcome_line1: "Ctrl + N  /  [+] 按钮 :  新建 SSH / Telnet 连接与会话管理",
    welcome_line2: "Ctrl + Tab  /  Ctrl + W :  切换标签页 / 关闭当前标签页",
    welcome_line3: "Ctrl + Shift + C / V  (或右键) :  复制 / 粘贴",
    welcome_line4: "Ctrl + Shift + L :  开始 / 停止会话输出日志记录",
    welcome_line5: "Ctrl + '+' / '-'  (或 Ctrl + 滚轮) :  调整字体大小",

    ctx_copy: "复制 (Ctrl+Shift+C)",
    ctx_paste: "粘贴 (Ctrl+Shift+V)",
    ctx_log_start: "开始会话日志 (Ctrl+Shift+L)",
    ctx_log_stop: "停止会话日志 (Ctrl+Shift+L)",
    ctx_clear: "清空屏幕与缓冲 (Ctrl+Shift+K)",
    ctx_reconnect: "重新连接当前标签 (Ctrl+Shift+R)",
    ctx_new_conn: "新建连接 / 会话管理 (Ctrl+N)",
    ctx_font: "字体与大小设置...",
    ctx_language: "语言 / Language",
    lang_auto: "跟随系统 (Auto)",

    font_dlg_title: "字体与大小设置",
    font_lbl_family: "终端字体",
    font_lbl_size: "字号 (pt)",
    font_chk_all: "显示所有系统字体（不仅限等宽字体）",
    font_lbl_preview: "预览",
    font_btn_ok: "确定",
    font_btn_reset: "默认",

    dlg_title: "StarT - 会话管理与新建连接",
    dlg_saved_sessions: "已保存会话 (双击连接)",
    dlg_btn_new: "+ 新建",
    dlg_btn_dup: "复制",
    dlg_btn_del: "删除",
    dlg_dup_suffix: " (副本)",
    dlg_conn_settings: "连接设置",
    dlg_lbl_name: "会话名称",
    dlg_lbl_proto: "协议",
    dlg_lbl_host: "主机 / IP",
    dlg_lbl_port: "端口",
    dlg_lbl_user: "用户名",
    dlg_lbl_auth: "SSH 认证",
    dlg_auth_pw: "密码 (Password)",
    dlg_auth_key: "私钥文件 (PEM / OpenSSH / PPK)",
    dlg_lbl_pass: "密码 / 口令",
    dlg_chk_savepass: "安全保存密码 (Windows DPAPI 加密)",
    dlg_lbl_keyfile: "密钥文件",
    dlg_btn_browse: "浏览",
    dlg_chk_keepalive: "发送终端保活信号 (Keepalive)",
    dlg_lbl_secs: "秒",
    dlg_chk_autolog: "连接时自动保存会话日志",
    dlg_lbl_logdir: "日志目录",
    dlg_btn_save: "保存配置",
    dlg_btn_connect: "连接 (Enter)",
    dlg_btn_cancel: "取消",
    dlg_alert_title: "输入提示",
    dlg_alert_host_connect: "请输入目标主机地址 (IP 或域名)。",
    dlg_alert_host_save: "请先输入要保存的主机地址。",
    dlg_alert_key_required: "请选择 SSH 私钥文件路径。",
    browse_key_title: "选择 SSH 私钥文件 (.pem / .ppk / OpenSSH)",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_resolution_and_strings() {
        assert_eq!(Lang::from_config("ko"), Lang::Ko);
        assert_eq!(Lang::from_config("en"), Lang::En);
        assert_eq!(Lang::from_config("ja"), Lang::Ja);
        assert_eq!(Lang::from_config("zh"), Lang::Zh);
        assert_eq!(Lang::Ko.strings().btn_copy, "복사");
        assert_eq!(Lang::En.strings().btn_copy, "Copy");
        assert_eq!(Lang::Ja.strings().btn_copy, "コピー");
        assert_eq!(Lang::Zh.strings().btn_copy, "复制");
        // System auto-detect returns a valid Lang
        let detected = Lang::from_config("auto");
        assert!(!detected.strings().app_title.is_empty());
    }
}
