//! What WirDrop says in Japanese, Simplified and Traditional Chinese, German, French and Spanish.
//!
//! Korean and English are in the code, side by side: `t!("받기", "Receive")`. Every other language is
//! here, under the English text. A text that's missing here, a language left out, or a `{name}` that
//! doesn't match the code's is a compile error; an entry the code no longer uses is a warning.
//!
//! Corrections are welcome: change the line and open a pull request. The names of Apple's and
//! Windows' own features follow what those systems call them in each language.

/// Makes `words!`, which gives the six translations of a text, from the list below.
macro_rules! plain {
    ($($en:tt => { ja: $ja:tt, zh_cn: $zh_cn:tt, zh_tw: $zh_tw:tt, de: $de:tt, fr: $fr:tt, es: $es:tt, })*) => {
        #[warn(unused_macro_rules)]
        macro_rules! words {
            $(($en) => { [$ja, $zh_cn, $zh_tw, $de, $fr, $es] };)*
        }
    };
}

/// Makes `formats!`, which fills in one of the six translations of a text with values, from the list
/// below. `$d` is a dollar sign: the inner macro needs its own.
macro_rules! with_values {
    ($d:tt $($en:tt => { ja: $ja:tt, zh_cn: $zh_cn:tt, zh_tw: $zh_tw:tt, de: $de:tt, fr: $fr:tt, es: $es:tt, })*) => {
        #[warn(unused_macro_rules)]
        macro_rules! formats {
            $(($en, $d which:expr, $d($d name:ident),+) => {
                match $d which {
                    0 => format!($ja, $d($d name = $d name),+),
                    1 => format!($zh_cn, $d($d name = $d name),+),
                    2 => format!($zh_tw, $d($d name = $d name),+),
                    3 => format!($de, $d($d name = $d name),+),
                    4 => format!($fr, $d($d name = $d name),+),
                    _ => format!($es, $d($d name = $d name),+),
                }
            };)*
        }
    };
}

plain! {
    // General
    "Clipboard" => {
        ja: "クリップボード",
        zh_cn: "剪贴板",
        zh_tw: "剪貼簿",
        de: "Zwischenablage",
        fr: "Presse-papiers",
        es: "Portapapeles",
    }
    "WirDrop's AirDrop engine: runs the USB Wi-Fi adapter and the awdl0 virtual network" => {
        ja: "WirDropのAirDropエンジン: USB Wi-Fiアダプターと仮想ネットワーク（awdl0）を動かします",
        zh_cn: "WirDrop 的隔空投送引擎：运行 USB 无线网卡和虚拟网络 awdl0",
        zh_tw: "WirDrop 的 AirDrop 引擎：執行 USB 無線網路卡和虛擬網路 awdl0",
        de: "AirDrop-Dienst von WirDrop: steuert den USB-WLAN-Adapter und das virtuelle Netzwerk awdl0",
        fr: "Moteur AirDrop de WirDrop : gère l’adaptateur Wi-Fi USB et le réseau virtuel awdl0",
        es: "Motor AirDrop de WirDrop: controla el adaptador Wi-Fi USB y la red virtual awdl0",
    }

    // Signing in to an Apple ID
    "This Apple ID is already signed in." => {
        ja: "このApple IDはすでにサインインしています。",
        zh_cn: "此 Apple ID 已登录。",
        zh_tw: "此 Apple ID 已經登入。",
        de: "Diese Apple-ID ist bereits angemeldet.",
        fr: "Cet identifiant Apple est déjà connecté.",
        es: "Este Apple ID ya ha iniciado sesión.",
    }
    "The sign-in tool (appleid.exe) is missing." => {
        ja: "サインインツール（appleid.exe）がありません。",
        zh_cn: "缺少登录工具 (appleid.exe)。",
        zh_tw: "缺少登入工具 (appleid.exe)。",
        de: "Das Anmeldeprogramm (appleid.exe) fehlt.",
        fr: "L’outil de connexion (appleid.exe) est introuvable.",
        es: "Falta la herramienta de inicio de sesión (appleid.exe).",
    }
    "Enter your Apple ID and password." => {
        ja: "Apple IDとパスワードを入力してください。",
        zh_cn: "请输入 Apple ID 和密码。",
        zh_tw: "請輸入 Apple ID 和密碼。",
        de: "Apple-ID und Passwort eingeben.",
        fr: "Saisissez votre identifiant Apple et votre mot de passe.",
        es: "Introduce tu Apple ID y la contraseña.",
    }
    "Signing in…" => {
        ja: "サインイン中…",
        zh_cn: "正在登录…",
        zh_tw: "正在登入…",
        de: "Anmeldung läuft …",
        fr: "Connexion…",
        es: "Iniciando sesión…",
    }
    "The sign-in tool stopped." => {
        ja: "サインインツールが途中で停止しました。",
        zh_cn: "登录工具意外停止。",
        zh_tw: "登入工具意外停止。",
        de: "Das Anmeldeprogramm wurde beendet.",
        fr: "L’outil de connexion s’est arrêté.",
        es: "La herramienta de inicio de sesión se ha detenido.",
    }
    "Checking the code…" => {
        ja: "コードを確認中…",
        zh_cn: "正在检查验证码…",
        zh_tw: "正在檢查驗證碼…",
        de: "Code wird geprüft …",
        fr: "Vérification du code…",
        es: "Comprobando el código…",
    }
    "Sign in to Apple ID" => {
        ja: "Apple IDにサインイン",
        zh_cn: "登录 Apple ID",
        zh_tw: "登入 Apple ID",
        de: "Mit Apple-ID anmelden",
        fr: "Connexion avec l’identifiant Apple",
        es: "Iniciar sesión con Apple ID",
    }
    "Your password isn't stored on this PC" => {
        ja: "パスワードはこのPCに保存されません",
        zh_cn: "密码不会存储在这台电脑上",
        zh_tw: "密碼不會儲存在這部電腦上",
        de: "Das Passwort wird nicht auf diesem PC gespeichert",
        fr: "Le mot de passe n’est pas enregistré sur ce PC",
        es: "La contraseña no se guarda en este PC",
    }
    "Apple ID (email or phone number)" => {
        ja: "Apple ID（メールまたは電話番号）",
        zh_cn: "Apple ID（电子邮件或电话号码）",
        zh_tw: "Apple ID（電子郵件或電話號碼）",
        de: "E-Mail oder Telefonnummer",
        fr: "E-mail ou numéro de téléphone",
        es: "Apple ID (correo o teléfono)",
    }
    "Next" => {
        ja: "次へ",
        zh_cn: "下一步",
        zh_tw: "下一步",
        de: "Weiter",
        fr: "Suivant",
        es: "Siguiente",
    }
    "Apple ID password" => {
        ja: "Apple IDのパスワード",
        zh_cn: "Apple ID 密码",
        zh_tw: "Apple ID 密碼",
        de: "Passwort der Apple-ID",
        fr: "Mot de passe de l’identifiant Apple",
        es: "Contraseña del Apple ID",
    }
    "Password" => {
        ja: "パスワード",
        zh_cn: "密码",
        zh_tw: "密碼",
        de: "Passwort",
        fr: "Mot de passe",
        es: "Contraseña",
    }
    "Sign In" => {
        ja: "サインイン",
        zh_cn: "登录",
        zh_tw: "登入",
        de: "Anmelden",
        fr: "Se connecter",
        es: "Iniciar sesión",
    }
    "The 6-digit code on your Apple device" => {
        ja: "Appleデバイスに表示された6桁のコード",
        zh_cn: "Apple 设备上显示的 6 位验证码",
        zh_tw: "Apple 裝置上顯示的 6 位數驗證碼",
        de: "Der 6-stellige Code auf deinem Apple-Gerät",
        fr: "Le code à 6 chiffres affiché sur votre appareil Apple",
        es: "El código de 6 dígitos de tu dispositivo Apple",
    }
    "iPhone Settings > your name > Sign-In & Security > Get Verification Code" => {
        ja: "iPhoneの「設定」> 自分の名前 >「サインインとセキュリティ」>「確認コードを入手」",
        zh_cn: "iPhone“设置”> 你的姓名 >“登录与安全性”>“获取验证码”",
        zh_tw: "iPhone「設定」> 你的姓名 >「登入與安全性」>「取得驗證碼」",
        de: "iPhone: Einstellungen > Name > Anmeldung & Sicherheit > Bestätigungscode erhalten",
        fr: "iPhone : Réglages > votre nom > Connexion et sécurité > Obtenir un code",
        es: "iPhone: Ajustes > tu nombre > Inicio de sesión y seguridad > Obtener código",
    }
    "Verification code" => {
        ja: "確認コード",
        zh_cn: "验证码",
        zh_tw: "驗證碼",
        de: "Bestätigungscode",
        fr: "Code de validation",
        es: "Código de verificación",
    }
    "6-digit code" => {
        ja: "6桁のコード",
        zh_cn: "6 位验证码",
        zh_tw: "6 位數驗證碼",
        de: "6-stelliger Code",
        fr: "Code à 6 chiffres",
        es: "Código de 6 dígitos",
    }
    "Verify" => {
        ja: "確認",
        zh_cn: "验证",
        zh_tw: "驗證",
        de: "Bestätigen",
        fr: "Valider",
        es: "Verificar",
    }
    "Connecting to Apple…" => {
        ja: "Appleに接続中…",
        zh_cn: "正在连接 Apple…",
        zh_tw: "正在連線到 Apple…",
        de: "Verbindung zu Apple …",
        fr: "Connexion à Apple…",
        es: "Conectando con Apple…",
    }
    "Downloading iCloud components… (once, 160 MB)" => {
        ja: "iCloudコンポーネントをダウンロード中…（初回のみ、160 MB）",
        zh_cn: "正在下载 iCloud 组件…（仅一次，160 MB）",
        zh_tw: "正在下載 iCloud 元件…（僅一次，160 MB）",
        de: "iCloud-Komponenten werden geladen … (einmalig, 160 MB)",
        fr: "Téléchargement des composants iCloud… (une fois, 160 Mo)",
        es: "Descargando componentes de iCloud… (una vez, 160 MB)",
    }
    "Unpacking iCloud components…" => {
        ja: "iCloudコンポーネントを展開中…",
        zh_cn: "正在解压 iCloud 组件…",
        zh_tw: "正在解壓縮 iCloud 元件…",
        de: "iCloud-Komponenten werden entpackt …",
        fr: "Extraction des composants iCloud…",
        es: "Descomprimiendo componentes de iCloud…",
    }
    "Signed in. Getting the certificate…" => {
        ja: "サインインしました。証明書を取得中…",
        zh_cn: "已登录。正在获取证书…",
        zh_tw: "已登入。正在取得憑證…",
        de: "Angemeldet. Zertifikat wird geladen …",
        fr: "Connecté. Obtention du certificat…",
        es: "Sesión iniciada. Obteniendo el certificado…",
    }
    "Waiting for Apple's server…" => {
        ja: "Appleのサーバーを待っています…",
        zh_cn: "正在等待 Apple 服务器…",
        zh_tw: "正在等待 Apple 伺服器…",
        de: "Warten auf den Apple-Server …",
        fr: "En attente du serveur d’Apple…",
        es: "Esperando al servidor de Apple…",
    }
    "Waiting for Apple to get ready… (up to 5 min)" => {
        ja: "Apple側の準備を待っています…（最大5分）",
        zh_cn: "正在等待 Apple 准备就绪…（最长 5 分钟）",
        zh_tw: "正在等待 Apple 準備就緒…（最長 5 分鐘）",
        de: "Apple bereitet alles vor … (bis zu 5 Min.)",
        fr: "Apple se prépare… (jusqu’à 5 min)",
        es: "Esperando a que Apple esté listo… (hasta 5 min)",
    }
    "Getting contacts…" => {
        ja: "連絡先を取得中…",
        zh_cn: "正在获取通讯录…",
        zh_tw: "正在取得聯絡人…",
        de: "Kontakte werden geladen …",
        fr: "Récupération des contacts…",
        es: "Obteniendo contactos…",
    }
    "Apple is issuing the certificate… (1–2 min)" => {
        ja: "Appleが証明書を発行中…（1〜2分）",
        zh_cn: "Apple 正在签发证书…（1–2 分钟）",
        zh_tw: "Apple 正在簽發憑證…（1–2 分鐘）",
        de: "Apple stellt das Zertifikat aus … (1–2 Min.)",
        fr: "Apple délivre le certificat… (1 à 2 min)",
        es: "Apple está emitiendo el certificado… (1–2 min)",
    }
    "Got the certificate" => {
        ja: "証明書を取得しました",
        zh_cn: "已获取证书",
        zh_tw: "已取得憑證",
        de: "Zertifikat erhalten",
        fr: "Certificat obtenu",
        es: "Certificado obtenido",
    }
    "Apple's server isn't answering. Try again later." => {
        ja: "Appleのサーバーが応答しません。しばらくしてからやり直してください。",
        zh_cn: "Apple 服务器没有响应，请稍后再试。",
        zh_tw: "Apple 伺服器沒有回應，請稍後再試。",
        de: "Der Apple-Server antwortet nicht. Bitte später erneut versuchen.",
        fr: "Le serveur d’Apple ne répond pas. Réessayez plus tard.",
        es: "El servidor de Apple no responde. Inténtalo más tarde.",
    }
    "The Apple ID or password is wrong." => {
        ja: "Apple IDまたはパスワードが違います。",
        zh_cn: "Apple ID 或密码不正确。",
        zh_tw: "Apple ID 或密碼不正確。",
        de: "Apple-ID oder Passwort ist falsch.",
        fr: "L’identifiant Apple ou le mot de passe est incorrect.",
        es: "El Apple ID o la contraseña no son correctos.",
    }
    "The verification code is wrong." => {
        ja: "確認コードが違います。",
        zh_cn: "验证码不正确。",
        zh_tw: "驗證碼不正確。",
        de: "Der Bestätigungscode ist falsch.",
        fr: "Le code de validation est incorrect.",
        es: "El código de verificación no es correcto.",
    }
    "Apple components didn't get ready. Try again later." => {
        ja: "Appleのコンポーネントを準備できませんでした。しばらくしてからやり直してください。",
        zh_cn: "Apple 组件未能准备就绪，请稍后再试。",
        zh_tw: "Apple 元件未能準備就緒，請稍後再試。",
        de: "Die Apple-Komponenten sind nicht bereit. Bitte später erneut versuchen.",
        fr: "Les composants Apple ne sont pas prêts. Réessayez plus tard.",
        es: "Los componentes de Apple no están listos. Inténtalo más tarde.",
    }
    "Couldn't sign in. Try again later." => {
        ja: "サインインできませんでした。しばらくしてからやり直してください。",
        zh_cn: "无法登录，请稍后再试。",
        zh_tw: "無法登入，請稍後再試。",
        de: "Anmeldung fehlgeschlagen. Bitte später erneut versuchen.",
        fr: "Connexion impossible. Réessayez plus tard.",
        es: "No se ha podido iniciar sesión. Inténtalo más tarde.",
    }
    "Signing in to Apple ID" => {
        ja: "Apple IDにサインイン中",
        zh_cn: "正在登录 Apple ID",
        zh_tw: "正在登入 Apple ID",
        de: "Anmeldung mit Apple-ID",
        fr: "Connexion en cours",
        es: "Iniciando sesión",
    }
    "Signing in" => {
        ja: "サインイン中",
        zh_cn: "正在登录",
        zh_tw: "正在登入",
        de: "Anmeldung",
        fr: "Connexion",
        es: "Iniciando sesión",
    }
    "Already signing in" => {
        ja: "すでにサインイン中です",
        zh_cn: "正在登录中",
        zh_tw: "正在登入中",
        de: "Anmeldung läuft bereits",
        fr: "Connexion déjà en cours",
        es: "Ya se está iniciando sesión",
    }
    "Try again when this sign-in is done." => {
        ja: "今のサインインが終わってからやり直してください。",
        zh_cn: "请在本次登录完成后再试。",
        zh_tw: "請在這次登入完成後再試。",
        de: "Bitte nach dieser Anmeldung erneut versuchen.",
        fr: "Réessayez une fois cette connexion terminée.",
        es: "Inténtalo de nuevo cuando termine este inicio de sesión.",
    }
    "Can't sign in to Apple ID" => {
        ja: "Apple IDにサインインできません",
        zh_cn: "无法登录 Apple ID",
        zh_tw: "無法登入 Apple ID",
        de: "Anmeldung mit Apple-ID nicht möglich",
        fr: "Connexion à l’identifiant Apple impossible",
        es: "No se puede iniciar sesión con Apple ID",
    }
    "The island didn't open. Restart WirDrop." => {
        ja: "アイランドを表示できませんでした。WirDropを再起動してください。",
        zh_cn: "无法打开灵动岛，请重新启动 WirDrop。",
        zh_tw: "無法開啟動態島，請重新啟動 WirDrop。",
        de: "Die Insel wurde nicht geöffnet. Bitte WirDrop neu starten.",
        fr: "L’îlot ne s’est pas ouvert. Redémarrez WirDrop.",
        es: "La isla no se ha abierto. Reinicia WirDrop.",
    }
    "Signed in to Apple ID" => {
        ja: "Apple IDにサインインしました",
        zh_cn: "已登录 Apple ID",
        zh_tw: "已登入 Apple ID",
        de: "Mit Apple-ID angemeldet",
        fr: "Connecté à l’identifiant Apple",
        es: "Sesión iniciada con Apple ID",
    }
    "Couldn't sign in to Apple ID" => {
        ja: "Apple IDにサインインできませんでした",
        zh_cn: "未能登录 Apple ID",
        zh_tw: "未能登入 Apple ID",
        de: "Anmeldung mit Apple-ID fehlgeschlagen",
        fr: "Échec de la connexion à l’identifiant Apple",
        es: "No se ha podido iniciar sesión con Apple ID",
    }
    "Sign In Again" => {
        ja: "もう一度サインイン",
        zh_cn: "重新登录",
        zh_tw: "重新登入",
        de: "Erneut anmelden",
        fr: "Se reconnecter",
        es: "Volver a iniciar sesión",
    }
    "Got the AirDrop certificate" => {
        ja: "AirDrop証明書を取得しました",
        zh_cn: "已获取隔空投送证书",
        zh_tw: "已取得 AirDrop 憑證",
        de: "AirDrop-Zertifikat erhalten",
        fr: "Certificat AirDrop obtenu",
        es: "Certificado de AirDrop obtenido",
    }
    "Couldn't get the AirDrop certificate" => {
        ja: "AirDrop証明書を取得できませんでした",
        zh_cn: "未能获取隔空投送证书",
        zh_tw: "未能取得 AirDrop 憑證",
        de: "AirDrop-Zertifikat nicht erhalten",
        fr: "Certificat AirDrop non obtenu",
        es: "No se ha obtenido el certificado de AirDrop",
    }
    "Sign in to Apple ID again" => {
        ja: "Apple IDにもう一度サインインしてください",
        zh_cn: "请重新登录 Apple ID",
        zh_tw: "請重新登入 Apple ID",
        de: "Bitte erneut mit Apple-ID anmelden",
        fr: "Reconnectez-vous à l’identifiant Apple",
        es: "Vuelve a iniciar sesión con Apple ID",
    }
    "This removes the AirDrop certificate and sign-in from this PC." => {
        ja: "このPCからAirDrop証明書とサインイン情報を削除します。",
        zh_cn: "将从这台电脑移除隔空投送证书和登录信息。",
        zh_tw: "將從這部電腦移除 AirDrop 憑證和登入資訊。",
        de: "Entfernt das AirDrop-Zertifikat und die Anmeldung von diesem PC.",
        fr: "Supprime de ce PC le certificat AirDrop et la connexion.",
        es: "Elimina de este PC el certificado de AirDrop y la sesión.",
    }
    "Sign Out" => {
        ja: "サインアウト",
        zh_cn: "退出登录",
        zh_tw: "登出",
        de: "Abmelden",
        fr: "Se déconnecter",
        es: "Cerrar sesión",
    }
    "Cancel" => {
        ja: "キャンセル",
        zh_cn: "取消",
        zh_tw: "取消",
        de: "Abbrechen",
        fr: "Annuler",
        es: "Cancelar",
    }

    // Cards on the island
    "Notification position" => {
        ja: "通知の位置",
        zh_cn: "通知位置",
        zh_tw: "通知位置",
        de: "Position der Mitteilungen",
        fr: "Position des notifications",
        es: "Posición de los avisos",
    }
    "Notifications appear here." => {
        ja: "通知はここに表示されます。",
        zh_cn: "通知会显示在这里。",
        zh_tw: "通知會顯示在這裡。",
        de: "Mitteilungen erscheinen hier.",
        fr: "Les notifications s’affichent ici.",
        es: "Los avisos aparecen aquí.",
    }
    "Decline" => {
        ja: "辞退",
        zh_cn: "拒绝",
        zh_tw: "拒絕",
        de: "Ablehnen",
        fr: "Refuser",
        es: "Rechazar",
    }
    "Always Accept" => {
        ja: "常に受け入れる",
        zh_cn: "始终接受",
        zh_tw: "一律接受",
        de: "Immer annehmen",
        fr: "Toujours accepter",
        es: "Aceptar siempre",
    }
    "Accept" => {
        ja: "受け入れる",
        zh_cn: "接受",
        zh_tw: "接受",
        de: "Annehmen",
        fr: "Accepter",
        es: "Aceptar",
    }
    "Receiving" => {
        ja: "受信中",
        zh_cn: "正在接收",
        zh_tw: "正在接收",
        de: "Empfang läuft",
        fr: "Réception",
        es: "Recibiendo",
    }
    "Receiving…" => {
        ja: "受信中…",
        zh_cn: "正在接收…",
        zh_tw: "正在接收…",
        de: "Wird empfangen …",
        fr: "Réception…",
        es: "Recibiendo…",
    }
    "Received" => {
        ja: "受信しました",
        zh_cn: "已接收",
        zh_tw: "已接收",
        de: "Empfangen",
        fr: "Reçu",
        es: "Recibido",
    }
    "Open" => {
        ja: "開く",
        zh_cn: "打开",
        zh_tw: "打開",
        de: "Öffnen",
        fr: "Ouvrir",
        es: "Abrir",
    }
    "Show in Folder" => {
        ja: "フォルダーを開く",
        zh_cn: "打开文件夹",
        zh_tw: "打開檔案夾",
        de: "Ordner öffnen",
        fr: "Ouvrir le dossier",
        es: "Abrir carpeta",
    }
    "Not received" => {
        ja: "受信できませんでした",
        zh_cn: "未接收",
        zh_tw: "未接收",
        de: "Nicht empfangen",
        fr: "Non reçu",
        es: "No recibido",
    }
    "No room" => {
        ja: "空き容量不足",
        zh_cn: "空间不足",
        zh_tw: "空間不足",
        de: "Kein Platz",
        fr: "Espace insuffisant",
        es: "Sin espacio",
    }
    "Link" => {
        ja: "リンク",
        zh_cn: "链接",
        zh_tw: "連結",
        de: "Link",
        fr: "Lien",
        es: "Enlace",
    }
    "Preparing" => {
        ja: "準備中",
        zh_cn: "正在准备",
        zh_tw: "正在準備",
        de: "Vorbereitung",
        fr: "Préparation",
        es: "Preparando",
    }
    "Preparing the USB adapter…" => {
        ja: "USBアダプターを準備中…",
        zh_cn: "正在准备 USB 网卡…",
        zh_tw: "正在準備 USB 網路卡…",
        de: "USB-Adapter wird vorbereitet …",
        fr: "Préparation de l’adaptateur USB…",
        es: "Preparando el adaptador USB…",
    }
    "Looking" => {
        ja: "検索中",
        zh_cn: "正在查找",
        zh_tw: "正在尋找",
        de: "Suche",
        fr: "Recherche",
        es: "Buscando",
    }
    "Looking for the device…" => {
        ja: "デバイスを探しています…",
        zh_cn: "正在查找设备…",
        zh_tw: "正在尋找裝置…",
        de: "Gerät wird gesucht …",
        fr: "Recherche de l’appareil…",
        es: "Buscando el dispositivo…",
    }
    "Preparing the files…" => {
        ja: "ファイルを準備中…",
        zh_cn: "正在准备文件…",
        zh_tw: "正在準備檔案…",
        de: "Dateien werden vorbereitet …",
        fr: "Préparation des fichiers…",
        es: "Preparando los archivos…",
    }
    "Waiting" => {
        ja: "待機中",
        zh_cn: "正在等待",
        zh_tw: "正在等待",
        de: "Warten",
        fr: "En attente",
        es: "Esperando",
    }
    "Waiting for acceptance…" => {
        ja: "相手の承認を待っています…",
        zh_cn: "正在等待对方接受…",
        zh_tw: "正在等待對方接受…",
        de: "Warten auf Annahme …",
        fr: "En attente d’acceptation…",
        es: "Esperando a que acepte…",
    }
    "Sending" => {
        ja: "送信中",
        zh_cn: "正在发送",
        zh_tw: "正在傳送",
        de: "Senden",
        fr: "Envoi",
        es: "Enviando",
    }
    "Sending…" => {
        ja: "送信中…",
        zh_cn: "正在发送…",
        zh_tw: "正在傳送…",
        de: "Wird gesendet …",
        fr: "Envoi…",
        es: "Enviando…",
    }
    "Sent" => {
        ja: "送信しました",
        zh_cn: "已发送",
        zh_tw: "已傳送",
        de: "Gesendet",
        fr: "Envoyé",
        es: "Enviado",
    }
    "Declined" => {
        ja: "辞退されました",
        zh_cn: "已被拒绝",
        zh_tw: "已被拒絕",
        de: "Abgelehnt",
        fr: "Refusé",
        es: "Rechazado",
    }
    "Not sent" => {
        ja: "送信できませんでした",
        zh_cn: "未发送",
        zh_tw: "未傳送",
        de: "Nicht gesendet",
        fr: "Non envoyé",
        es: "No enviado",
    }
    "Send Again" => {
        ja: "もう一度送信",
        zh_cn: "重新发送",
        zh_tw: "重新傳送",
        de: "Erneut senden",
        fr: "Renvoyer",
        es: "Reenviar",
    }

    // The engine and setup
    "Administrator permission wasn't given." => {
        ja: "管理者の許可が得られませんでした。",
        zh_cn: "未获得管理员权限。",
        zh_tw: "未取得系統管理員權限。",
        de: "Administratorrechte wurden nicht erteilt.",
        fr: "Les droits d’administrateur n’ont pas été accordés.",
        es: "No se ha concedido el permiso de administrador.",
    }
    "Couldn't turn on the Explorer menu" => {
        ja: "エクスプローラーのメニューを有効にできませんでした",
        zh_cn: "无法启用资源管理器菜单",
        zh_tw: "無法啟用檔案總管選單",
        de: "Explorer-Menü nicht aktiviert",
        fr: "Menu de l’Explorateur non activé",
        es: "Menú del Explorador no activado",
    }
    "Plug in the USB adapter" => {
        ja: "USBアダプターを接続してください",
        zh_cn: "请插入 USB 网卡",
        zh_tw: "請插入 USB 網路卡",
        de: "USB-Adapter anschließen",
        fr: "Branchez l’adaptateur USB",
        es: "Conecta el adaptador USB",
    }
    "WirDrop starts as soon as a T3U Nano or BE6500UA is in." => {
        ja: "T3U NanoまたはBE6500UAを接続すると、すぐに始まります。",
        zh_cn: "插入 T3U Nano 或 BE6500UA 后，WirDrop 会立即启动。",
        zh_tw: "插入 T3U Nano 或 BE6500UA 後，WirDrop 會立即啟動。",
        de: "WirDrop startet, sobald ein T3U Nano oder BE6500UA eingesteckt ist.",
        fr: "WirDrop démarre dès qu’un T3U Nano ou un BE6500UA est branché.",
        es: "WirDrop se inicia en cuanto conectas un T3U Nano o un BE6500UA.",
    }
    "Administrator permission needed" => {
        ja: "管理者の許可が必要です",
        zh_cn: "需要管理员权限",
        zh_tw: "需要系統管理員權限",
        de: "Administratorrechte erforderlich",
        fr: "Droits d’administrateur requis",
        es: "Se necesita permiso de administrador",
    }
    "Allow it to install or update the AirDrop engine." => {
        ja: "AirDropエンジンをインストールまたは更新するために許可してください。",
        zh_cn: "请允许安装或更新隔空投送引擎。",
        zh_tw: "請允許安裝或更新 AirDrop 引擎。",
        de: "Bitte zulassen, um den AirDrop-Dienst zu installieren oder zu aktualisieren.",
        fr: "Autorisez l’installation ou la mise à jour du moteur AirDrop.",
        es: "Permite instalar o actualizar el motor de AirDrop.",
    }
    "Try Again" => {
        ja: "もう一度試す",
        zh_cn: "重试",
        zh_tw: "再試一次",
        de: "Erneut versuchen",
        fr: "Réessayer",
        es: "Reintentar",
    }
    "Logs are on your desktop" => {
        ja: "ログをデスクトップに保存しました",
        zh_cn: "日志已保存到桌面",
        zh_tw: "記錄已儲存到桌面",
        de: "Protokolle liegen auf dem Desktop",
        fr: "Les journaux sont sur le Bureau",
        es: "Los registros están en el escritorio",
    }
    "Names, addresses and file names are masked. Look inside before you send them." => {
        ja: "名前、アドレス、ファイル名は伏せてあります。送る前に中身を確認できます。",
        zh_cn: "姓名、地址和文件名均已隐去。发送前可以先打开查看。",
        zh_tw: "姓名、位址和檔案名稱均已遮蔽。傳送前可以先打開查看。",
        de: "Namen, Adressen und Dateinamen sind unkenntlich. Vor dem Senden kurz prüfen.",
        fr: "Les noms, adresses et noms de fichiers sont masqués. Vérifiez le contenu avant de les envoyer.",
        es: "Los nombres, direcciones y archivos están ocultos. Revísalos antes de enviarlos.",
    }
    "Couldn't gather the logs" => {
        ja: "ログを集められませんでした",
        zh_cn: "无法收集日志",
        zh_tw: "無法收集記錄",
        de: "Fehler beim Sammeln der Protokolle",
        fr: "Impossible de rassembler les journaux",
        es: "No se han podido reunir los registros",
    }
    "Connecting the USB adapter…" => {
        ja: "USBアダプターに接続中…",
        zh_cn: "正在连接 USB 网卡…",
        zh_tw: "正在連接 USB 網路卡…",
        de: "USB-Adapter wird verbunden …",
        fr: "Connexion de l’adaptateur USB…",
        es: "Conectando el adaptador USB…",
    }
    "No USB adapter" => {
        ja: "USBアダプターなし",
        zh_cn: "没有 USB 网卡",
        zh_tw: "沒有 USB 網路卡",
        de: "Kein USB-Adapter",
        fr: "Aucun adaptateur USB",
        es: "Sin adaptador USB",
    }
    "Administrator permission needed · Click to retry" => {
        ja: "管理者の許可が必要です · クリックして再試行",
        zh_cn: "需要管理员权限 · 点击重试",
        zh_tw: "需要系統管理員權限 · 按一下重試",
        de: "Administratorrechte erforderlich · Klicken zum Wiederholen",
        fr: "Droits d’administrateur requis · Cliquez pour réessayer",
        es: "Se necesita permiso de administrador · Haz clic para reintentar",
    }
    "Reconnecting the USB adapter…" => {
        ja: "USBアダプターに再接続中…",
        zh_cn: "正在重新连接 USB 网卡…",
        zh_tw: "正在重新連接 USB 網路卡…",
        de: "USB-Adapter wird neu verbunden …",
        fr: "Reconnexion de l’adaptateur USB…",
        es: "Reconectando el adaptador USB…",
    }
    "Off" => {
        ja: "オフ",
        zh_cn: "关闭",
        zh_tw: "關閉",
        de: "Aus",
        fr: "Désactivé",
        es: "Desactivado",
    }

    // Installing the Windows App Runtime
    "Windows App Runtime needed" => {
        ja: "Windows App Runtimeが必要です",
        zh_cn: "需要 Windows App Runtime",
        zh_tw: "需要 Windows App Runtime",
        de: "Windows App Runtime erforderlich",
        fr: "Windows App Runtime requis",
        es: "Se necesita Windows App Runtime",
    }
    "Microsoft's component for the device list and menus (125 MB)." => {
        ja: "デバイスのリストとメニューに使うMicrosoftのコンポーネントです（125 MB）。",
        zh_cn: "这是设备列表和菜单所用的 Microsoft 组件 (125 MB)。",
        zh_tw: "這是裝置列表和選單所用的 Microsoft 元件 (125 MB)。",
        de: "Microsoft-Komponente für Geräteliste und Menüs (125 MB).",
        fr: "Composant Microsoft pour la liste des appareils et les menus (125 Mo).",
        es: "Componente de Microsoft para la lista de dispositivos y los menús (125 MB).",
    }
    "Setup needed" => {
        ja: "インストールが必要",
        zh_cn: "需要安装",
        zh_tw: "需要安裝",
        de: "Installation nötig",
        fr: "Installation requise",
        es: "Hay que instalarlo",
    }
    "Not Now" => {
        ja: "今はしない",
        zh_cn: "以后再说",
        zh_tw: "稍後再說",
        de: "Nicht jetzt",
        fr: "Plus tard",
        es: "Ahora no",
    }
    "Install" => {
        ja: "インストール",
        zh_cn: "安装",
        zh_tw: "安裝",
        de: "Installieren",
        fr: "Installer",
        es: "Instalar",
    }
    "Installing" => {
        ja: "インストール中",
        zh_cn: "正在安装",
        zh_tw: "正在安裝",
        de: "Installation",
        fr: "Installation",
        es: "Instalando",
    }
    "Installing…" => {
        ja: "インストール中…",
        zh_cn: "正在安装…",
        zh_tw: "正在安裝…",
        de: "Wird installiert …",
        fr: "Installation…",
        es: "Instalando…",
    }
    "Downloading…" => {
        ja: "ダウンロード中…",
        zh_cn: "正在下载…",
        zh_tw: "正在下載…",
        de: "Wird geladen …",
        fr: "Téléchargement…",
        es: "Descargando…",
    }
    "Windows App Runtime installed" => {
        ja: "Windows App Runtimeをインストールしました",
        zh_cn: "已安装 Windows App Runtime",
        zh_tw: "已安裝 Windows App Runtime",
        de: "Windows App Runtime installiert",
        fr: "Windows App Runtime installé",
        es: "Windows App Runtime instalado",
    }
    "The device list and menus work now." => {
        ja: "デバイスのリストとメニューを使えるようになりました。",
        zh_cn: "设备列表和菜单现在可以使用了。",
        zh_tw: "裝置列表和選單現在可以使用了。",
        de: "Geräteliste und Menüs funktionieren jetzt.",
        fr: "La liste des appareils et les menus fonctionnent maintenant.",
        es: "La lista de dispositivos y los menús ya funcionan.",
    }
    "Installed" => {
        ja: "インストールしました",
        zh_cn: "已安装",
        zh_tw: "已安裝",
        de: "Installiert",
        fr: "Installé",
        es: "Instalado",
    }
    "Choose Device" => {
        ja: "デバイスを選択",
        zh_cn: "选择设备",
        zh_tw: "選擇裝置",
        de: "Gerät wählen",
        fr: "Choisir l’appareil",
        es: "Elegir dispositivo",
    }
    "Windows App Runtime not installed" => {
        ja: "Windows App Runtimeをインストールできませんでした",
        zh_cn: "无法安装 Windows App Runtime",
        zh_tw: "無法安裝 Windows App Runtime",
        de: "Windows App Runtime nicht installiert",
        fr: "Windows App Runtime non installé",
        es: "Windows App Runtime no instalado",
    }
    "Not installed" => {
        ja: "インストールできませんでした",
        zh_cn: "未能安装",
        zh_tw: "未能安裝",
        de: "Nicht installiert",
        fr: "Non installé",
        es: "No instalado",
    }
    "Download Page" => {
        ja: "ダウンロードページ",
        zh_cn: "下载页面",
        zh_tw: "下載頁面",
        de: "Download-Seite",
        fr: "Page de téléchargement",
        es: "Página de descarga",
    }
    "Check the internet connection and try again." => {
        ja: "インターネット接続を確認して、もう一度お試しください。",
        zh_cn: "请检查网络连接后重试。",
        zh_tw: "請檢查網路連線後再試一次。",
        de: "Prüfe die Internetverbindung und versuche es erneut.",
        fr: "Vérifiez la connexion Internet et réessayez.",
        es: "Comprueba la conexión a internet e inténtalo de nuevo.",
    }
    "Couldn't open the device list" => {
        ja: "デバイスのリストを開けませんでした",
        zh_cn: "无法打开设备列表",
        zh_tw: "無法打開裝置列表",
        de: "Geräteliste konnte nicht geöffnet werden",
        fr: "Impossible d’ouvrir la liste des appareils",
        es: "No se pudo abrir la lista de dispositivos",
    }
    "Quit WirDrop and open it again." => {
        ja: "WirDropを終了して、もう一度開いてください。",
        zh_cn: "请退出 WirDrop，然后重新打开。",
        zh_tw: "請結束 WirDrop，然後重新打開。",
        de: "Beende WirDrop und öffne es erneut.",
        fr: "Quittez WirDrop, puis rouvrez-le.",
        es: "Cierra WirDrop y vuelve a abrirlo.",
    }
    "Install Windows App Runtime (125 MB)" => {
        ja: "Windows App Runtimeをインストール（125 MB）",
        zh_cn: "安装 Windows App Runtime (125 MB)",
        zh_tw: "安裝 Windows App Runtime (125 MB)",
        de: "Windows App Runtime installieren (125 MB)",
        fr: "Installer Windows App Runtime (125 Mo)",
        es: "Instalar Windows App Runtime (125 MB)",
    }

    // Sending
    "Nothing to send" => {
        ja: "送信するものがありません",
        zh_cn: "没有可发送的内容",
        zh_tw: "沒有可傳送的內容",
        de: "Nichts zu senden",
        fr: "Rien à envoyer",
        es: "Nada que enviar",
    }
    "There are no files or folders to send." => {
        ja: "送信できるファイルやフォルダーがありません。",
        zh_cn: "没有可发送的文件或文件夹。",
        zh_tw: "沒有可傳送的檔案或檔案夾。",
        de: "Es gibt keine Dateien oder Ordner zum Senden.",
        fr: "Il n’y a aucun fichier ou dossier à envoyer.",
        es: "No hay archivos ni carpetas que enviar.",
    }
    "Copy a file, a link, a picture or some text first." => {
        ja: "先にファイル、リンク、画像、テキストのいずれかをコピーしてください。",
        zh_cn: "请先复制文件、链接、图片或文字。",
        zh_tw: "請先拷貝檔案、連結、圖片或文字。",
        de: "Bitte zuerst eine Datei, einen Link, ein Bild oder Text kopieren.",
        fr: "Copiez d’abord un fichier, un lien, une image ou du texte.",
        es: "Copia antes un archivo, un enlace, una imagen o texto.",
    }
    "Nothing on the clipboard to send" => {
        ja: "クリップボードに送信できるものがありません",
        zh_cn: "剪贴板上没有可发送的内容",
        zh_tw: "剪貼簿上沒有可傳送的內容",
        de: "Nichts in der Zwischenablage zum Senden",
        fr: "Rien à envoyer dans le presse-papiers",
        es: "No hay nada que enviar en el portapapeles",
    }
    "Files to send with AirDrop" => {
        ja: "AirDropで送信するファイル",
        zh_cn: "要用隔空投送发送的文件",
        zh_tw: "要用 AirDrop 傳送的檔案",
        de: "Dateien zum Senden mit AirDrop",
        fr: "Fichiers à envoyer avec AirDrop",
        es: "Archivos para enviar con AirDrop",
    }

    // The tray menu
    "Quit" => {
        ja: "終了",
        zh_cn: "退出",
        zh_tw: "結束",
        de: "Beenden",
        fr: "Quitter",
        es: "Salir",
    }
    "Send clipboard" => {
        ja: "クリップボードを送信",
        zh_cn: "发送剪贴板",
        zh_tw: "傳送剪貼簿",
        de: "Zwischenablage senden",
        fr: "Envoyer le presse-papiers",
        es: "Enviar portapapeles",
    }
    "Receive" => {
        ja: "受信",
        zh_cn: "接收",
        zh_tw: "接收",
        de: "Empfangen",
        fr: "Recevoir",
        es: "Recibir",
    }
    "Folder" => {
        ja: "フォルダー",
        zh_cn: "文件夹",
        zh_tw: "檔案夾",
        de: "Ordner",
        fr: "Dossier",
        es: "Carpeta",
    }
    "Open at boot" => {
        ja: "起動時に開く",
        zh_cn: "开机时启动",
        zh_tw: "開機時啟動",
        de: "Beim Start öffnen",
        fr: "Ouvrir au démarrage",
        es: "Abrir al encender",
    }
    "Gather logs" => {
        ja: "ログを集める",
        zh_cn: "收集日志",
        zh_tw: "收集記錄",
        de: "Protokolle sammeln",
        fr: "Rassembler les journaux",
        es: "Reunir registros",
    }
    "Updating…" => {
        ja: "更新中…",
        zh_cn: "正在更新…",
        zh_tw: "正在更新…",
        de: "Wird aktualisiert …",
        fr: "Mise à jour…",
        es: "Actualizando…",
    }
    "Contacts only" => {
        ja: "連絡先のみ",
        zh_cn: "仅限联系人",
        zh_tw: "只限聯絡人",
        de: "Nur Kontakte",
        fr: "Contacts uniquement",
        es: "Solo contactos",
    }
    "Everyone" => {
        ja: "すべての人",
        zh_cn: "所有人",
        zh_tw: "所有人",
        de: "Jeder",
        fr: "Tout le monde",
        es: "Todos",
    }
    "Copy to clipboard" => {
        ja: "クリップボードにコピー",
        zh_cn: "拷贝到剪贴板",
        zh_tw: "拷貝到剪貼簿",
        de: "In Zwischenablage kopieren",
        fr: "Copier dans le presse-papiers",
        es: "Copiar al portapapeles",
    }
    "Known devices" => {
        ja: "記憶したデバイス",
        zh_cn: "已记住的设备",
        zh_tw: "已記住的裝置",
        de: "Bekannte Geräte",
        fr: "Appareils connus",
        es: "Dispositivos conocidos",
    }
    "Always accept" => {
        ja: "常に受け入れる",
        zh_cn: "始终接受",
        zh_tw: "一律接受",
        de: "Immer annehmen",
        fr: "Toujours accepter",
        es: "Aceptar siempre",
    }
    "This PC's Bluetooth is off" => {
        ja: "PCのBluetoothがオフです",
        zh_cn: "电脑的蓝牙已关闭",
        zh_tw: "電腦的藍牙已關閉",
        de: "Bluetooth ist an diesem PC aus",
        fr: "Le Bluetooth de ce PC est désactivé",
        es: "El Bluetooth de este PC está desactivado",
    }
    "This PC has no Bluetooth" => {
        ja: "このPCにはBluetoothがありません",
        zh_cn: "这台电脑没有蓝牙",
        zh_tw: "這部電腦沒有藍牙",
        de: "Dieser PC hat kein Bluetooth",
        fr: "Ce PC n’a pas de Bluetooth",
        es: "Este PC no tiene Bluetooth",
    }
    "Turn on Bluetooth" => {
        ja: "Bluetoothをオンにする",
        zh_cn: "打开蓝牙",
        zh_tw: "開啟藍牙",
        de: "Bluetooth einschalten",
        fr: "Activer le Bluetooth",
        es: "Activar el Bluetooth",
    }
    "Looking for nearby devices…" => {
        ja: "近くのデバイスを探しています…",
        zh_cn: "正在查找附近的设备…",
        zh_tw: "正在尋找附近的裝置…",
        de: "Geräte in der Nähe werden gesucht …",
        fr: "Recherche d’appareils à proximité…",
        es: "Buscando dispositivos cercanos…",
    }
    "Nothing received yet" => {
        ja: "まだ受信していません",
        zh_cn: "尚未接收过任何内容",
        zh_tw: "尚未接收過任何內容",
        de: "Noch nichts empfangen",
        fr: "Rien reçu pour l’instant",
        es: "Aún no se ha recibido nada",
    }
    "Always ask" => {
        ja: "毎回確認",
        zh_cn: "每次询问",
        zh_tw: "每次詢問",
        de: "Immer fragen",
        fr: "Toujours demander",
        es: "Preguntar siempre",
    }
    "Block" => {
        ja: "ブロック",
        zh_cn: "屏蔽",
        zh_tw: "封鎖",
        de: "Blockieren",
        fr: "Bloquer",
        es: "Bloquear",
    }
    "Remove from list" => {
        ja: "リストから削除",
        zh_cn: "从列表中移除",
        zh_tw: "從列表中移除",
        de: "Aus Liste entfernen",
        fr: "Retirer de la liste",
        es: "Quitar de la lista",
    }
    "Top left" => {
        ja: "左上",
        zh_cn: "左上",
        zh_tw: "左上",
        de: "Oben links",
        fr: "En haut à gauche",
        es: "Arriba a la izquierda",
    }
    "Top" => {
        ja: "上",
        zh_cn: "上",
        zh_tw: "上",
        de: "Oben",
        fr: "En haut",
        es: "Arriba",
    }
    "Top right" => {
        ja: "右上",
        zh_cn: "右上",
        zh_tw: "右上",
        de: "Oben rechts",
        fr: "En haut à droite",
        es: "Arriba a la derecha",
    }
    "Left" => {
        ja: "左",
        zh_cn: "左",
        zh_tw: "左",
        de: "Links",
        fr: "À gauche",
        es: "Izquierda",
    }
    "Center" => {
        ja: "中央",
        zh_cn: "居中",
        zh_tw: "置中",
        de: "Mitte",
        fr: "Au centre",
        es: "Centro",
    }
    "Right" => {
        ja: "右",
        zh_cn: "右",
        zh_tw: "右",
        de: "Rechts",
        fr: "À droite",
        es: "Derecha",
    }
    "Bottom left" => {
        ja: "左下",
        zh_cn: "左下",
        zh_tw: "左下",
        de: "Unten links",
        fr: "En bas à gauche",
        es: "Abajo a la izquierda",
    }
    "Bottom" => {
        ja: "下",
        zh_cn: "下",
        zh_tw: "下",
        de: "Unten",
        fr: "En bas",
        es: "Abajo",
    }
    "Bottom right" => {
        ja: "右下",
        zh_cn: "右下",
        zh_tw: "右下",
        de: "Unten rechts",
        fr: "En bas à droite",
        es: "Abajo a la derecha",
    }
    "Sign in again…" => {
        ja: "もう一度サインイン…",
        zh_cn: "重新登录…",
        zh_tw: "重新登入…",
        de: "Erneut anmelden …",
        fr: "Se reconnecter…",
        es: "Volver a iniciar sesión…",
    }
    "Sign out…" => {
        ja: "サインアウト…",
        zh_cn: "退出登录…",
        zh_tw: "登出…",
        de: "Abmelden …",
        fr: "Se déconnecter…",
        es: "Cerrar sesión…",
    }
    "Not signed in" => {
        ja: "サインインしていません",
        zh_cn: "未登录",
        zh_tw: "未登入",
        de: "Nicht angemeldet",
        fr: "Non connecté",
        es: "Sin iniciar sesión",
    }
    "Add another Apple ID…" => {
        ja: "別のApple IDを追加…",
        zh_cn: "添加其他 Apple ID…",
        zh_tw: "加入其他 Apple ID…",
        de: "Weitere Apple-ID hinzufügen …",
        fr: "Ajouter un autre identifiant Apple…",
        es: "Añadir otro Apple ID…",
    }
    "Sign in with Apple ID…" => {
        ja: "Apple IDでサインイン…",
        zh_cn: "登录 Apple ID…",
        zh_tw: "登入 Apple ID…",
        de: "Mit Apple-ID anmelden …",
        fr: "Se connecter avec un identifiant Apple…",
        es: "Iniciar sesión con Apple ID…",
    }
    "Folder for received files" => {
        ja: "受信したファイルの保存先",
        zh_cn: "存放接收文件的文件夹",
        zh_tw: "存放接收檔案的檔案夾",
        de: "Ordner für empfangene Dateien",
        fr: "Dossier des fichiers reçus",
        es: "Carpeta para los archivos recibidos",
    }
    "AirDrop name" => {
        ja: "AirDropの名前",
        zh_cn: "隔空投送名称",
        zh_tw: "AirDrop 名稱",
        de: "AirDrop-Name",
        fr: "Nom AirDrop",
        es: "Nombre de AirDrop",
    }
    "Enter: Save · Esc: Cancel" => {
        ja: "Enter: 保存 · Esc: キャンセル",
        zh_cn: "Enter：保存 · Esc：取消",
        zh_tw: "Enter：儲存 · Esc：取消",
        de: "Enter: Sichern · Esc: Abbrechen",
        fr: "Entrée : enregistrer · Échap : annuler",
        es: "Intro: guardar · Esc: cancelar",
    }

    // Why a transfer stopped
    "The other device didn't answer." => {
        ja: "相手のデバイスが応答しませんでした。",
        zh_cn: "对方设备没有响应。",
        zh_tw: "對方裝置沒有回應。",
        de: "Das andere Gerät hat nicht geantwortet.",
        fr: "L’autre appareil n’a pas répondu.",
        es: "El otro dispositivo no ha respondido.",
    }
    "Stopped: no response." => {
        ja: "応答がないため停止しました。",
        zh_cn: "没有响应，已停止。",
        zh_tw: "沒有回應，已停止。",
        de: "Abgebrochen: keine Antwort.",
        fr: "Arrêté : aucune réponse.",
        es: "Detenido: sin respuesta.",
    }
    "The other device refused it." => {
        ja: "相手のデバイスが受け取りませんでした。",
        zh_cn: "对方设备拒绝接收。",
        zh_tw: "對方裝置拒絕接收。",
        de: "Das andere Gerät hat es nicht angenommen.",
        fr: "L’autre appareil a refusé l’envoi.",
        es: "El otro dispositivo lo ha rechazado.",
    }
    "The sender stopped." => {
        ja: "送信側が停止しました。",
        zh_cn: "发送方已停止。",
        zh_tw: "傳送方已停止。",
        de: "Der Absender hat abgebrochen.",
        fr: "L’expéditeur a arrêté l’envoi.",
        es: "El remitente lo ha detenido.",
    }
    "Device search stopped." => {
        ja: "デバイスの検索が停止しました。",
        zh_cn: "设备查找已停止。",
        zh_tw: "裝置尋找已停止。",
        de: "Die Gerätesuche wurde beendet.",
        fr: "La recherche d’appareils s’est arrêtée.",
        es: "La búsqueda de dispositivos se ha detenido.",
    }
    "This PC's Bluetooth is off. Turn it on first." => {
        ja: "PCのBluetoothがオフです。先にオンにしてください。",
        zh_cn: "电脑的蓝牙已关闭，请先打开。",
        zh_tw: "電腦的藍牙已關閉，請先開啟。",
        de: "Bluetooth ist an diesem PC aus. Bitte zuerst einschalten.",
        fr: "Le Bluetooth de ce PC est désactivé. Activez-le d’abord.",
        es: "El Bluetooth de este PC está desactivado. Actívalo antes.",
    }
    "Not found. Check that its screen and AirDrop are on." => {
        ja: "見つかりません。画面とAirDropはオンですか？",
        zh_cn: "找不到设备。屏幕和隔空投送都打开了吗？",
        zh_tw: "找不到裝置。螢幕和 AirDrop 都開啟了嗎？",
        de: "Nicht gefunden. Sind Bildschirm und AirDrop an?",
        fr: "Introuvable. L’écran et AirDrop sont-ils activés ?",
        es: "No encontrado. ¿Pantalla y AirDrop activados?",
    }
    "The engine stopped." => {
        ja: "エンジンが停止しました。",
        zh_cn: "引擎已停止。",
        zh_tw: "引擎已停止。",
        de: "Der AirDrop-Dienst wurde beendet.",
        fr: "Le moteur s’est arrêté.",
        es: "El motor se ha detenido.",
    }
    "Not enough storage." => {
        ja: "空き容量が足りません。",
        zh_cn: "存储空间不足。",
        zh_tw: "儲存空間不足。",
        de: "Nicht genug Speicherplatz.",
        fr: "Espace de stockage insuffisant.",
        es: "No hay suficiente espacio.",
    }
    "The connection was lost." => {
        ja: "接続が切れました。",
        zh_cn: "连接已断开。",
        zh_tw: "連線已中斷。",
        de: "Die Verbindung wurde getrennt.",
        fr: "La connexion a été perdue.",
        es: "Se ha perdido la conexión.",
    }
    "The transfer stopped." => {
        ja: "転送が中断されました。",
        zh_cn: "传输已中断。",
        zh_tw: "傳輸已中斷。",
        de: "Die Übertragung wurde abgebrochen.",
        fr: "Le transfert s’est interrompu.",
        es: "La transferencia se ha interrumpido.",
    }
}

with_values! { $
    "Service setup ended with code {code} (setup.log)" => {
        ja: "サービスのセットアップがコード{code}で終了しました（setup.log）",
        zh_cn: "服务安装以代码 {code} 结束 (setup.log)",
        zh_tw: "服務安裝以代碼 {code} 結束 (setup.log)",
        de: "Die Dienstinstallation endete mit Code {code} (setup.log)",
        fr: "L’installation du service s’est terminée avec le code {code} (setup.log)",
        es: "La instalación del servicio terminó con el código {code} (setup.log)",
    }
    "The sign-in tool didn't start. ({e})" => {
        ja: "サインインツールを起動できませんでした。（{e}）",
        zh_cn: "无法启动登录工具。({e})",
        zh_tw: "無法啟動登入工具。({e})",
        de: "Das Anmeldeprogramm wurde nicht gestartet. ({e})",
        fr: "L’outil de connexion n’a pas démarré. ({e})",
        es: "La herramienta de inicio de sesión no se ha iniciado. ({e})",
    }
    "Signing in to {email} again" => {
        ja: "{email}にもう一度サインインします",
        zh_cn: "重新登录 {email}",
        zh_tw: "重新登入 {email}",
        de: "Erneute Anmeldung bei {email}",
        fr: "Reconnexion à {email}",
        es: "Volver a iniciar sesión en {email}",
    }
    "{label} · The certificate arrives in a few minutes." => {
        ja: "{label} · 証明書は数分以内に自動で届きます。",
        zh_cn: "{label} · 证书将在几分钟内自动获取。",
        zh_tw: "{label} · 憑證將在幾分鐘內自動取得。",
        de: "{label} · Das Zertifikat kommt in wenigen Minuten.",
        fr: "{label} · Le certificat arrive dans quelques minutes.",
        es: "{label} · El certificado llegará en unos minutos.",
    }
    "{who} · Sign in again." => {
        ja: "{who} · もう一度サインインしてください。",
        zh_cn: "{who} · 请重新登录。",
        zh_tw: "{who} · 請重新登入。",
        de: "{who} · Bitte erneut anmelden.",
        fr: "{who} · Reconnectez-vous.",
        es: "{who} · Vuelve a iniciar sesión.",
    }
    "Couldn't renew the sign-in for {who}." => {
        ja: "{who}のサインインを更新できませんでした。",
        zh_cn: "无法续期 {who} 的登录。",
        zh_tw: "無法更新 {who} 的登入。",
        de: "Die Anmeldung von {who} konnte nicht erneuert werden.",
        fr: "Impossible de renouveler la connexion de {who}.",
        es: "No se ha podido renovar la sesión de {who}.",
    }
    "Setup error ({code}). See logs\\setup.log." => {
        ja: "セットアップエラー（{code}）。logs\\setup.logを確認してください。",
        zh_cn: "安装错误 ({code})。请查看 logs\\setup.log。",
        zh_tw: "安裝錯誤 ({code})。請查看 logs\\setup.log。",
        de: "Einrichtungsfehler ({code}). Siehe logs\\setup.log.",
        fr: "Erreur d’installation ({code}). Voir logs\\setup.log.",
        es: "Error de instalación ({code}). Consulta logs\\setup.log.",
    }
    "Error from Microsoft's installer ({code})" => {
        ja: "Microsoftのインストーラーのエラー（{code}）",
        zh_cn: "Microsoft 安装程序出错 ({code})",
        zh_tw: "Microsoft 安裝程式發生錯誤 ({code})",
        de: "Fehler im Installationsprogramm von Microsoft ({code})",
        fr: "Erreur du programme d’installation de Microsoft ({code})",
        es: "Error del instalador de Microsoft ({code})",
    }
    "Sign out of {label}?" => {
        ja: "{label}からサインアウトしますか？",
        zh_cn: "要退出登录 {label} 吗？",
        zh_tw: "要登出 {label} 嗎？",
        de: "Von {label} abmelden?",
        fr: "Se déconnecter de {label} ?",
        es: "¿Cerrar la sesión de {label}?",
    }
    "Receiving from {sender}" => {
        ja: "{sender}から受信中",
        zh_cn: "正在从 {sender} 接收",
        zh_tw: "正在從 {sender} 接收",
        de: "Empfang von {sender}",
        fr: "Réception depuis {sender}",
        es: "Recibiendo de {sender}",
    }
    "Receiving from {sender}…" => {
        ja: "{sender}から受信中…",
        zh_cn: "正在从 {sender} 接收…",
        zh_tw: "正在從 {sender} 接收…",
        de: "Empfang von {sender} …",
        fr: "Réception depuis {sender}…",
        es: "Recibiendo de {sender}…",
    }
    "Received from {sender}" => {
        ja: "{sender}から受信しました",
        zh_cn: "已接收来自 {sender} 的内容",
        zh_tw: "已接收來自 {sender} 的內容",
        de: "Empfangen von {sender}",
        fr: "Reçu de {sender}",
        es: "Recibido de {sender}",
    }
    "Couldn't receive from {sender}" => {
        ja: "{sender}から受信できませんでした",
        zh_cn: "未能接收来自 {sender} 的内容",
        zh_tw: "未能接收來自 {sender} 的內容",
        de: "Empfang von {sender} fehlgeschlagen",
        fr: "Échec de la réception depuis {sender}",
        es: "No se ha podido recibir de {sender}",
    }
    "No room for files from {sender}" => {
        ja: "{sender}: 空き容量が足りません",
        zh_cn: "没有空间接收来自 {sender} 的文件",
        zh_tw: "沒有空間接收來自 {sender} 的檔案",
        de: "Kein Platz für Dateien von {sender}",
        fr: "Espace insuffisant : {sender}",
        es: "Sin espacio: {sender}",
    }
    "It needs {need}, and {left} is left." => {
        ja: "{need}必要ですが、空きは{left}です。",
        zh_cn: "需要 {need}，仅剩 {left}。",
        zh_tw: "需要 {need}，僅剩 {left}。",
        de: "Benötigt {need}, frei sind {left}.",
        fr: "Il faut {need}, il reste {left}.",
        es: "Necesita {need} y quedan {left}.",
    }
    "Link from {sender}" => {
        ja: "{sender}からのリンク",
        zh_cn: "来自 {sender} 的链接",
        zh_tw: "來自 {sender} 的連結",
        de: "Link von {sender}",
        fr: "Lien de {sender}",
        es: "Enlace de {sender}",
    }
    "Sending to {target}" => {
        ja: "{target}に送信中",
        zh_cn: "正在发送到 {target}",
        zh_tw: "正在傳送到 {target}",
        de: "Senden an {target}",
        fr: "Envoi à {target}",
        es: "Enviando a {target}",
    }
    "Sent to {target}" => {
        ja: "{target}に送信しました",
        zh_cn: "已发送到 {target}",
        zh_tw: "已傳送到 {target}",
        de: "An {target} gesendet",
        fr: "Envoyé à {target}",
        es: "Enviado a {target}",
    }
    "{target} declined" => {
        ja: "{target}が辞退しました",
        zh_cn: "{target} 已拒绝",
        zh_tw: "{target} 已拒絕",
        de: "{target} hat abgelehnt",
        fr: "{target} a refusé",
        es: "{target} lo ha rechazado",
    }
    "Couldn't send to {target}" => {
        ja: "{target}に送信できませんでした",
        zh_cn: "未能发送到 {target}",
        zh_tw: "未能傳送到 {target}",
        de: "Senden an {target} fehlgeschlagen",
        fr: "Échec de l’envoi à {target}",
        es: "No se ha podido enviar a {target}",
    }
    "Ready · {name}" => {
        ja: "準備完了 · {name}",
        zh_cn: "就绪 · {name}",
        zh_tw: "就緒 · {name}",
        de: "Bereit · {name}",
        fr: "Prêt · {name}",
        es: "Listo · {name}",
    }
    "WirDrop – Sending ({sending})" => {
        ja: "WirDrop – 送信中 ({sending})",
        zh_cn: "WirDrop – 正在发送 ({sending})",
        zh_tw: "WirDrop – 正在傳送 ({sending})",
        de: "WirDrop – Senden ({sending})",
        fr: "WirDrop – Envoi ({sending})",
        es: "WirDrop – Enviando ({sending})",
    }
    "Install {version}" => {
        ja: "{version}をインストール",
        zh_cn: "安装 {version}",
        zh_tw: "安裝 {version}",
        de: "{version} installieren",
        fr: "Installer {version}",
        es: "Instalar {version}",
    }
    "Sending to {target}{done}" => {
        ja: "{target}に送信中{done}",
        zh_cn: "正在发送到 {target}{done}",
        zh_tw: "正在傳送到 {target}{done}",
        de: "Senden an {target}{done}",
        fr: "Envoi à {target}{done}",
        es: "Enviando a {target}{done}",
    }
    "Link · {site}" => {
        ja: "リンク · {site}",
        zh_cn: "链接 · {site}",
        zh_tw: "連結 · {site}",
        de: "Link · {site}",
        fr: "Lien · {site}",
        es: "Enlace · {site}",
    }
    "{n} items" => {
        ja: "{n}項目",
        zh_cn: "{n} 个项目",
        zh_tw: "{n} 個項目",
        de: "{n} Objekte",
        fr: "{n} éléments",
        es: "{n} elementos",
    }
    "{n} file" => {
        ja: "ファイル{n}件",
        zh_cn: "{n} 个文件",
        zh_tw: "{n} 個檔案",
        de: "{n} Datei",
        fr: "{n} fichier",
        es: "{n} archivo",
    }
    "{n} files" => {
        ja: "ファイル{n}件",
        zh_cn: "{n} 个文件",
        zh_tw: "{n} 個檔案",
        de: "{n} Dateien",
        fr: "{n} fichiers",
        es: "{n} archivos",
    }
    "{n} link" => {
        ja: "リンク{n}件",
        zh_cn: "{n} 个链接",
        zh_tw: "{n} 個連結",
        de: "{n} Link",
        fr: "{n} lien",
        es: "{n} enlace",
    }
    "{n} links" => {
        ja: "リンク{n}件",
        zh_cn: "{n} 个链接",
        zh_tw: "{n} 個連結",
        de: "{n} Links",
        fr: "{n} liens",
        es: "{n} enlaces",
    }
    "{n} photo" => {
        ja: "写真{n}枚",
        zh_cn: "{n} 张照片",
        zh_tw: "{n} 張照片",
        de: "{n} Foto",
        fr: "{n} photo",
        es: "{n} foto",
    }
    "{n} photos" => {
        ja: "写真{n}枚",
        zh_cn: "{n} 张照片",
        zh_tw: "{n} 張照片",
        de: "{n} Fotos",
        fr: "{n} photos",
        es: "{n} fotos",
    }
    "{n} video" => {
        ja: "ビデオ{n}本",
        zh_cn: "{n} 个视频",
        zh_tw: "{n} 部影片",
        de: "{n} Video",
        fr: "{n} vidéo",
        es: "{n} vídeo",
    }
    "{n} videos" => {
        ja: "ビデオ{n}本",
        zh_cn: "{n} 个视频",
        zh_tw: "{n} 部影片",
        de: "{n} Videos",
        fr: "{n} vidéos",
        es: "{n} vídeos",
    }
    "{n} photos and videos" => {
        ja: "写真とビデオ{n}件",
        zh_cn: "{n} 个照片和视频",
        zh_tw: "{n} 個照片和影片",
        de: "{n} Fotos und Videos",
        fr: "{n} photos et vidéos",
        es: "{n} fotos y vídeos",
    }
    "Wants to share {what}." => {
        ja: "{what}を送ろうとしています。",
        zh_cn: "想要共享 {what}。",
        zh_tw: "想要分享 {what}。",
        de: "Möchte {what} teilen.",
        fr: "Souhaite partager {what}.",
        es: "Quiere compartir {what}.",
    }
    "{first} and {more} more" => {
        ja: "{first} 他{more}件",
        zh_cn: "{first} 和另外 {more} 项",
        zh_tw: "{first} 和另外 {more} 個",
        de: "{first} und {more} weitere",
        fr: "{first} et {more} de plus",
        es: "{first} y {more} más",
    }
    "A file's name is too long: {name}" => {
        ja: "ファイル名が長すぎます: {name}",
        zh_cn: "文件名过长：{name}",
        zh_tw: "檔案名稱過長：{name}",
        de: "Ein Dateiname ist zu lang: {name}",
        fr: "Nom de fichier trop long : {name}",
        es: "Un nombre de archivo es demasiado largo: {name}",
    }
    "A file's name can't be sent: {name}" => {
        ja: "送信できないファイル名です: {name}",
        zh_cn: "无法发送此文件名：{name}",
        zh_tw: "無法傳送此檔案名稱：{name}",
        de: "Ein Dateiname kann nicht gesendet werden: {name}",
        fr: "Nom de fichier impossible à envoyer : {name}",
        es: "No se puede enviar un nombre de archivo: {name}",
    }
    "{speed}/s · {left} left" => {
        ja: "{speed}/s · 残り{left}",
        zh_cn: "{speed}/s · 剩余 {left}",
        zh_tw: "{speed}/s · 剩餘 {left}",
        de: "{speed}/s · noch {left}",
        fr: "{speed}/s · {left} restantes",
        es: "{speed}/s · quedan {left}",
    }
    "{amount} · {took} · avg {speed}/s" => {
        ja: "{amount} · {took} · 平均{speed}/s",
        zh_cn: "{amount} · {took} · 平均 {speed}/s",
        zh_tw: "{amount} · {took} · 平均 {speed}/s",
        de: "{amount} · {took} · Ø {speed}/s",
        fr: "{amount} · {took} · moy. {speed}/s",
        es: "{amount} · {took} · media {speed}/s",
    }
    "{secs} s" => {
        ja: "{secs}秒",
        zh_cn: "{secs} 秒",
        zh_tw: "{secs} 秒",
        de: "{secs} s",
        fr: "{secs} s",
        es: "{secs} s",
    }
    "{m} min" => {
        ja: "{m}分",
        zh_cn: "{m} 分钟",
        zh_tw: "{m} 分鐘",
        de: "{m} Min.",
        fr: "{m} min",
        es: "{m} min",
    }
    "{m} min {s} s" => {
        ja: "{m}分{s}秒",
        zh_cn: "{m} 分 {s} 秒",
        zh_tw: "{m} 分 {s} 秒",
        de: "{m} Min. {s} s",
        fr: "{m} min {s} s",
        es: "{m} min {s} s",
    }
    "{h} h {m} min" => {
        ja: "{h}時間{m}分",
        zh_cn: "{h} 小时 {m} 分",
        zh_tw: "{h} 小時 {m} 分",
        de: "{h} Std. {m} Min.",
        fr: "{h} h {m} min",
        es: "{h} h {m} min",
    }
}
