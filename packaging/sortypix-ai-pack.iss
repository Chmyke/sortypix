; Sortypix AI pack: the optional models of Sortypix (suggestions, search, tags). No program:
; Sortypix 0.5 and later finds them here. Same AppId and folder as the separate "Sortypix AI"
; application of versions 0.3 to 0.4.2, which it replaces once Sortypix itself is installed.
; Built by build-ai-pack.ps1, which verifies the model files and passes their folder as
; /DModels and the generated notices as /DNotices. Its version only changes with the models.
#define PackVersion "1.0"
#ifndef Models
  #error Build with build-ai-pack.ps1 (it verifies the models and defines Models).
#endif
#ifndef Notices
  #error Build with build-ai-pack.ps1 (it writes the notices and defines Notices).
#endif
[Setup]
AppId={{A6C7B8C5-53FC-4328-9F7A-47FD7275B225}
AppName=Sortypix AI pack
AppVersion={#PackVersion}
AppVerName=Sortypix AI pack {#PackVersion} beta
AppPublisher=Mickael Mancini
; Sortypix looks for the models in this folder: it is not a choice.
DefaultDirName={localappdata}\Programs\Sortypix AI
UsePreviousAppDir=no
DisableDirPage=yes
PrivilegesRequired=lowest
UsePreviousLanguage=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
DisableWelcomePage=no
DisableReadyPage=yes
SetupIconFile=..\assets\sortypix.ico
UninstallDisplayName=Sortypix AI pack (beta)
Compression=lzma2
SolidCompression=yes
OutputDir=out
OutputBaseFilename=Sortypix-AI-Pack-{#PackVersion}
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
[Messages]
french.WelcomeLabel2=Ce pack ajoute à Sortypix (0.5 ou plus récent) un modèle qui tourne sur cet ordinateur : recherche par ce que montrent les photos, étiquettes et suggestions. Il ne déplace jamais une photo de lui-même et ne va jamais sur Internet.%n%nIl demande environ 0,6 Go d'espace disque. Sortypix trie très bien sans lui.
english.WelcomeLabel2=This pack gives Sortypix (0.5 or later) a model that runs on this computer: search by what photos show, tags and suggestions. It never moves a photo by itself and never goes online.%n%nIt needs about 0.6 GB of disk space. Sortypix sorts very well without it.
[InstallDelete]
; The separate application, only when Sortypix is there to take over.
Type: files; Name: "{app}\sortypix-ai.exe"; Check: SortypixInstalled
Type: files; Name: "{app}\sortypix.png"; Check: SortypixInstalled
Type: files; Name: "{autoprograms}\Sortypix AI.lnk"; Check: SortypixInstalled
Type: files; Name: "{autodesktop}\Sortypix AI.lnk"; Check: SortypixInstalled
[Files]
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Notices}"; DestDir: "{app}"; DestName: "THIRD-PARTY-NOTICES.txt"; Flags: ignoreversion
Source: "{#Models}\onnxruntime.dll"; DestDir: "{app}\models"; Flags: ignoreversion
Source: "{#Models}\visual-int8.onnx"; DestDir: "{app}\models"; Flags: ignoreversion
Source: "{#Models}\textual-int8.onnx"; DestDir: "{app}\models"; Flags: ignoreversion
Source: "{#Models}\tokenizer.json"; DestDir: "{app}\models"; Flags: ignoreversion
Source: "{#Models}\aesthetic-l14.bin"; DestDir: "{app}\models"; Flags: ignoreversion
[Registry]
Root: HKCU; Subkey: "Software\Classes\Directory\shell\SortypixAI"; ValueType: none; Flags: deletekey dontcreatekey uninsdeletekey; Check: SortypixInstalled
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\SortypixAI"; ValueType: none; Flags: deletekey dontcreatekey uninsdeletekey; Check: SortypixInstalled
[Code]
function SortypixInstalled: Boolean;
begin
  Result := FileExists(ExpandConstant('{localappdata}\Programs\Sortypix\sortypix.exe'));
end;
