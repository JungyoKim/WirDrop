; WirDrop's setup program (Inno Setup 6). It asks for administrator rights once, which WirDrop
; then never needs again: updates come through the engine service (src/update.rs).
;
;   iscc /DAppVersion=0.2.0 /DStage=<folder stage.ps1 filled> /O<output folder> WirDrop.iss
;
; Everything goes in Program Files\WirDrop (the engine service runs from there, so the folder is
; fixed). Then WirDrop.exe --setup, elevated: the engine service, the USB adapter on Windows' own
; WinUSB driver (if it's plugged in; else when it first is), and the Explorer menu. Uninstalling
; undoes those, gives the adapter back to Windows' Wi-Fi driver, and leaves the user's data
; (%LOCALAPPDATA%\WirDrop: settings, the Apple ID sign-in) in place.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
; The file version takes numbers only: for a prerelease (0.2.13-beta.1), its number part.
#ifndef FileVersion
  #define FileVersion AppVersion
#endif
#ifndef Stage
  #define Stage "..\..\target\stage"
#endif

[Setup]
AppId={{CB92A120-402F-4DA5-886C-E97B51B04397}
AppName=WirDrop
AppVersion={#AppVersion}
AppVerName=WirDrop {#AppVersion}
AppPublisher=WirDrop
AppPublisherURL=https://github.com/JungyoKim/WirDrop
AppSupportURL=https://github.com/JungyoKim/WirDrop/issues
AppUpdatesURL=https://github.com/JungyoKim/WirDrop/releases
VersionInfoVersion={#FileVersion}
DefaultDirName={autopf}\WirDrop
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=admin
UsedUserAreasWarning=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
OutputBaseFilename=WirDrop-Setup-{#AppVersion}
SetupIconFile=..\..\crates\app\res\wirdrop.ico
UninstallDisplayIcon={app}\WirDrop.exe
UninstallDisplayName=WirDrop
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=no
; A running WirDrop (the tray app, the engine, the Explorer menu's surrogate) holds its files. The
; engine service and its usbfwd run in another session, out of Restart Manager's reach, so
; PrepareToInstall below stops them first.
CloseApplications=force
RestartApplications=no

[Languages]
; Setup speaks the Windows display language, and the first of these for any other one: English.
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "korean"; MessagesFile: "compiler:Languages\Korean.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"
; Inno Setup keeps its Chinese files apart from its installer, so they're here
; (github.com/jrsoftware/issrc, Files/Languages/Unofficial, is-6_7_1).
Name: "chinesesimplified"; MessagesFile: "languages\ChineseSimplified.isl"
Name: "chinesetraditional"; MessagesFile: "languages\ChineseTraditional.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
korean.Autostart=Windows를 켤 때 WirDrop 실행
korean.Preparing=AirDrop 엔진과 USB 어댑터, 탐색기 메뉴를 준비하는 중...
korean.Launch=WirDrop 실행
english.Autostart=Start WirDrop with Windows
english.Preparing=Setting up the AirDrop engine, the USB adapter and the Explorer menu...
english.Launch=Start WirDrop
japanese.Autostart=Windowsの起動時にWirDropを実行する
japanese.Preparing=AirDropエンジン、USBアダプター、エクスプローラーのメニューを準備しています...
japanese.Launch=WirDropを起動
chinesesimplified.Autostart=随 Windows 启动 WirDrop
chinesesimplified.Preparing=正在设置隔空投送引擎、USB 网卡和资源管理器菜单...
chinesesimplified.Launch=启动 WirDrop
chinesetraditional.Autostart=隨 Windows 啟動 WirDrop
chinesetraditional.Preparing=正在設定 AirDrop 引擎、USB 網路卡和檔案總管選單...
chinesetraditional.Launch=啟動 WirDrop
german.Autostart=WirDrop mit Windows starten
german.Preparing=AirDrop-Dienst, USB-Adapter und Explorer-Menü werden eingerichtet ...
german.Launch=WirDrop starten
french.Autostart=Lancer WirDrop au démarrage de Windows
french.Preparing=Configuration du moteur AirDrop, de l’adaptateur USB et du menu de l’Explorateur...
french.Launch=Lancer WirDrop
spanish.Autostart=Iniciar WirDrop con Windows
spanish.Preparing=Configurando el motor de AirDrop, el adaptador USB y el menú del Explorador...
spanish.Launch=Iniciar WirDrop

[Tasks]
Name: "autostart"; Description: "{cm:Autostart}"

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Excludes: "*.old-*"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
; 끝낸 뒤 다시 켤 수 있게 시작 메뉴에 둡니다 (모든 사용자).
Name: "{autoprograms}\WirDrop"; Filename: "{app}\WirDrop.exe"; WorkingDir: "{app}"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "WirDrop"; ValueData: """{app}\WirDrop.exe"" --autostart"; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\WirDrop.exe"; Parameters: "--setup --service on --driver on --menu on"; StatusMsg: "{cm:Preparing}"; Flags: runhidden waituntilterminated
Filename: "{app}\WirDrop.exe"; Description: "{cm:Launch}"; Flags: postinstall nowait runasoriginaluser

[UninstallRun]
Filename: "{app}\WirDrop.exe"; Parameters: "--exit"; Flags: runhidden waituntilterminated; RunOnceId: "Exit"
Filename: "{app}\WirDrop.exe"; Parameters: "--setup --menu off --service off --driver off"; Flags: runhidden waituntilterminated; RunOnceId: "Teardown"

[UninstallDelete]
; Updates add and replace files the install didn't list.
Type: filesandordirs; Name: "{app}"

[Code]
// 이미 설치된 WirDrop 위에 설치할 때: 트레이 앱을 끝내고 엔진 서비스를 멈춘 뒤, 그래도 남은
// WirDrop과 usbfwd를 끝냅니다. 설치가 끝나면 [Run]이 서비스를 다시 켜고 앱을 띄웁니다.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  if FileExists(ExpandConstant('{app}\WirDrop.exe')) then
    Exec(ExpandConstant('{app}\WirDrop.exe'), '--exit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  // net stop은 서비스가 멈출 때까지 기다립니다 (없거나 이미 멈췄으면 그냥 끝납니다).
  Exec(ExpandConstant('{sys}\net.exe'), 'stop WirDropEngine', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM usbfwd.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM WirDrop.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;

