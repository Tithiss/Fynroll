[Setup]
AppId=Fynroll.Tithiss
AppName=Flick by Tithiss
AppVersion={#Version}
AppPublisher=Tithiss
AppPublisherURL=https://tithiss.github.io/Fynroll/
AppSupportURL=https://github.com/Tithiss/Fynroll/issues
AppUpdatesURL=https://github.com/Tithiss/Fynroll/releases/latest
DefaultDirName={localappdata}\Programs\Fynroll
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
MinVersion=10.0.22000
WizardStyle=modern
SetupIconFile=Fynroll.ico
UninstallDisplayIcon={app}\Fynroll.exe
OutputBaseFilename=Fynroll-Setup
VersionInfoVersion={#Version}.0
Compression=lzma2
SolidCompression=yes
ExtraDiskSpaceRequired=250000000
CloseApplications=no
RestartApplications=no
DisableWelcomePage=no
ShowLanguageDialog=auto

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Messages]
english.WelcomeLabel2=Install Flick for your Windows account. Setup prepares FFmpeg from GitHub (~119 MB) unless a verified copy is available.%n%nRecordings go to Videos\Fynroll. Opening the app starts replay capture. If switching from a portable copy, disable Start with Windows there and quit from the tray first.
french.WelcomeLabel2=Installez Flick pour votre compte Windows. L’installation prépare FFmpeg depuis GitHub (~119 Mo) sauf si une copie vérifiée est disponible.%n%nVos clips seront dans Vidéos\Fynroll. L’ouverture de l’application démarre la capture. Pour migrer, désactivez le démarrage automatique dans la version portable puis quittez-la dans la zone de notification.

[CustomMessages]
english.Import=Copy clips and preferences from a portable Flick folder
french.Import=Copier les clips et les préférences d’une version portable de Flick
english.Choose=Choose the old folder containing Fynroll.exe. Files with matching names are skipped. The originals stay in place. Check free space for the extra copies.
french.Choose=Choisissez le dossier contenant l’ancien Fynroll.exe. Les fichiers de même nom sont ignorés. Les originaux restent en place. Vérifiez l’espace disponible pour les copies.
english.Folder=Portable folder
french.Folder=Dossier portable
english.Quit=Quit Flick from the Windows system tray before continuing.
french.Quit=Quittez Flick depuis la zone de notification avant de continuer.
english.Preparing=Preparing your library and verifying FFmpeg…
french.Preparing=Préparation de votre bibliothèque et vérification de FFmpeg…
english.Offline=FFmpeg could not be prepared. Flick will retry when you open it.
french.Offline=Impossible de préparer FFmpeg. Flick réessaiera au lancement.
english.Failed=Setup could not finish preparing your library. Keep the originals and check permissions and free space.
french.Failed=La préparation de la bibliothèque a échoué. Gardez les originaux et vérifiez les autorisations et l’espace disponible.
english.Launch=Open Flick and start replay capture
french.Launch=Ouvrir Flick et démarrer la capture

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
Name: "import"; Description: "{cm:Import}"; Flags: unchecked checkedonce

[Files]
Source: "{#Stage}\Fynroll.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\installed.flag"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\*.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\*.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\Source.zip"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Flick by Tithiss"; Filename: "{app}\Fynroll.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\Flick by Tithiss"; Filename: "{app}\Fynroll.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\Fynroll.exe"; Description: "{cm:Launch}"; WorkingDir: "{app}"; Flags: postinstall nowait skipifsilent

[UninstallRun]
Filename: "{app}\Fynroll.exe"; Parameters: "--remove-startup"; Flags: waituntilterminated skipifdoesntexist; RunOnceId: "FynrollStartup"

[UninstallDelete]
Type: files; Name: "{app}\Fynroll.exe.previous"
Type: files; Name: "{app}\Fynroll-ffmpeg-9.1.exe"

[Code]
var
  Old: TInputDirWizardPage;

procedure InitializeWizard;
var D: String;
begin
  Old := CreateInputDirPage(wpSelectTasks, CustomMessage('Import'), CustomMessage('Folder'),
    CustomMessage('Choose'), False, '');
  Old.Add(CustomMessage('Folder'));
  if not RegQueryStringValue(HKCU,'Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders',
     '{374DE290-123F-4565-9164-39C4925E467B}', D) then D := ExpandConstant('{%USERPROFILE}\Downloads');
  D := AddBackslash(D) + 'Fynroll-Windows';
  if FileExists(ExpandConstant('{src}\Fynroll-Windows\Fynroll.exe')) then
    D := ExpandConstant('{src}\Fynroll-Windows');
  Old.Values[0] := ExpandConstant('{param:PORTABLE|' + D + '}');
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = Old.ID) and not WizardIsTaskSelected('import');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if (FindWindowByWindowName('Fynroll') <> 0) or (FindWindowByWindowName('Flick by Tithiss') <> 0) then Result := CustomMessage('Quit')
  else if WizardIsTaskSelected('import') and
     (not FileExists(AddBackslash(Old.Values[0]) + 'Fynroll.exe') or
      (CompareText(RemoveBackslashUnlessRoot(Old.Values[0]), ExpandConstant('{app}')) = 0)) then
    Result := CustomMessage('Choose');
end;

function InitializeUninstall(): Boolean;
begin
  Result := (FindWindowByWindowName('Fynroll') = 0) and (FindWindowByWindowName('Flick by Tithiss') = 0);
  if not Result then SuppressibleMsgBox(CustomMessage('Quit'), mbError, MB_OK, IDOK);
end;

procedure CurStepChanged(Step: TSetupStep);
var Args: String; Code: Integer;
begin
  if Step <> ssPostInstall then Exit;
  WizardForm.StatusLabel.Caption := CustomMessage('Preparing');
  Args := '--prepare-installed';
  if WizardIsTaskSelected('import') then Args := Args + ' "' + RemoveBackslashUnlessRoot(Old.Values[0]) + '"';
  if not Exec(ExpandConstant('{app}\Fynroll.exe'), Args, ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code) then Code := 1;
  if Code = 2 then SuppressibleMsgBox(CustomMessage('Offline'), mbInformation, MB_OK, IDOK)
  else if Code <> 0 then SuppressibleMsgBox(CustomMessage('Failed'), mbError, MB_OK, IDOK);
end;

