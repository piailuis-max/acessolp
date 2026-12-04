[Setup]
AppId={{8E9B3A12-4F5C-4D89-9A1B-7C6E5D4F3B21}
AppName=AcessoLP
AppVersion=0.1.0
AppPublisher=Luis Piai
DefaultDirName={autopf}\AcessoLP
DefaultGroupName=AcessoLP
PrivilegesRequired=admin
OutputDir=..\dist-installer
OutputBaseFilename=AcessoLP-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "portuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\dist-win\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\AcessoLP"; Filename: "{app}\acessolp_app.exe"
Name: "{group}\Desinstalar AcessoLP"; Filename: "{uninstallexe}"
Name: "{autodesktop}\AcessoLP"; Filename: "{app}\acessolp_app.exe"; Tasks: desktopicon

[Run]
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AcessoLP UDP 45890"""; Flags: runhidden; StatusMsg: "Configurando Firewall do Windows..."
Filename: "netsh"; Parameters: "advfirewall firewall add rule name=""AcessoLP UDP 45890"" dir=in action=allow protocol=UDP localport=45890"; Flags: runhidden; StatusMsg: "Liberando porta UDP 45890 no Firewall..."
Filename: "{app}\acessolp_app.exe"; Description: "{cm:LaunchProgram,AcessoLP}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "netsh"; Parameters: "advfirewall firewall delete rule name=""AcessoLP UDP 45890"""; Flags: runhidden; RunOnceId: "RemoveFirewallRule"

[Registry]
Root: HKLM; Subkey: "SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System"; ValueType: dword; ValueName: "SoftwareSASGeneration"; ValueData: 1; Flags: uninsdeletevalue