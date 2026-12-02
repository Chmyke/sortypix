#define AppVersion "0.4.2"
[Setup]
AppId={{738617A0-A20C-4305-8CF2-7DB1491952AB}
AppName=Sortypix
AppVersion={#AppVersion}
AppPublisher=Mickael Mancini
DefaultDirName={localappdata}\Programs\Sortypix
PrivilegesRequired=lowest
; Versions before 0.4.2 spoke English only: the language comes from Windows, not the last setup.
UsePreviousLanguage=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
DisableReadyPage=yes
SetupIconFile=..\assets\sortypix.ico
UninstallDisplayIcon={app}\sortypix.exe
Compression=lzma2
SolidCompression=yes
OutputDir=out
OutputBaseFilename=Sortypix-Setup-{#AppVersion}
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
[CustomMessages]
english.OpenWith=Open with Sortypix
french.OpenWith=Ouvrir avec Sortypix
english.UninstallBlocked=Windows could not remove the Sortypix Explorer integration. No application files were removed. Close open context menus and try again. Details: %LOCALAPPDATA%\Sortypix\explorer-registration.txt
french.UninstallBlocked=Windows n'a pas pu retirer l'intégration de Sortypix à l'Explorateur. Aucun fichier de l'application n'a été supprimé. Fermez les menus contextuels ouverts et réessayez. Détails : %LOCALAPPDATA%\Sortypix\explorer-registration.txt
english.MenuFailed=Sortypix is installed, but Windows could not register its modern Explorer menu. See %LOCALAPPDATA%\Sortypix\explorer-registration.txt for details.
french.MenuFailed=Sortypix est installé, mais Windows n'a pas pu enregistrer son menu moderne de l'Explorateur. Détails : %LOCALAPPDATA%\Sortypix\explorer-registration.txt
[Files]
Source: "..\target\release\sortypix.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\sortypix_shell.dll"; DestDir: "{app}"; DestName: "sortypix_shell-{#AppVersion}.dll"; Flags: ignoreversion
Source: "..\assets\sortypix.png"; DestDir: "{app}"; Flags: ignoreversion
Source: "out\Sortypix-Explorer-{#AppVersion}.msix"; DestDir: "{app}"; Flags: ignoreversion
Source: "explorer\register.ps1"; DestDir: "{app}"; DestName: "register-explorer.ps1"; Flags: ignoreversion
[InstallDelete]
Type: files; Name: "{app}\Sortypix-Explorer-*.msix"
[Icons]
Name: "{autoprograms}\Sortypix"; Filename: "{app}\sortypix.exe"
Name: "{autodesktop}\Sortypix"; Filename: "{app}\sortypix.exe"
[Registry]
; The installer's language is Sortypix's first language (read once, if the person never chose).
Root: HKCU; Subkey: "Software\Sortypix"; ValueType: string; ValueName: "Language"; ValueData: "{language}"; Flags: createvalueifdoesntexist uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Directory\shell\Sortypix"; ValueType: string; ValueName: ""; ValueData: "{cm:OpenWith}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\Sortypix"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\sortypix.exe"
Root: HKCU; Subkey: "Software\Classes\Directory\shell\Sortypix\command"; ValueType: string; ValueName: ""; ValueData: """{app}\sortypix.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\Sortypix"; ValueType: string; ValueName: ""; ValueData: "{cm:OpenWith}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\Sortypix"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\sortypix.exe"
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\Sortypix\command"; ValueType: string; ValueName: ""; ValueData: """{app}\sortypix.exe"" ""%V"""
[Code]
function InitializeUninstall(): Boolean;
var
  ResultCode: Integer;
begin
  Result := Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' + ExpandConstant('{app}\register-explorer.ps1') + '" -Unregister',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Result := Result and (ResultCode = 0);
  if not Result then begin
    Log('Uninstall stopped: Explorer identity could not be removed. Files retained.');
    if not UninstallSilent then
      MsgBox(CustomMessage('UninstallBlocked'), mbError, MB_OK);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
  WindowsVersion: TWindowsVersion;
begin
  if CurStep = ssPostInstall then begin
    GetWindowsVersionEx(WindowsVersion);
    if WindowsVersion.Build >= 22000 then begin
      if not Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
        '-NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' + ExpandConstant('{app}\register-explorer.ps1') + '"',
        '', SW_HIDE, ewWaitUntilTerminated, ResultCode) or (ResultCode <> 0) then begin
        Log('Modern Explorer menu registration failed. See %LOCALAPPDATA%\Sortypix\explorer-registration.txt');
        if not WizardSilent then
          MsgBox(CustomMessage('MenuFailed'), mbError, MB_OK);
      end;
    end;
  end;
end;
[Run]
Filename: "{app}\sortypix.exe"; Description: "{cm:LaunchProgram,Sortypix}"; Flags: nowait postinstall skipifsilent
