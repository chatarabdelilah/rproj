[Setup]
AppId=rproj
AppName=rproj
AppVersion={#Version}
VersionInfoProductName=rproj
VersionInfoVersion={#Version}
VersionInfoProductTextVersion={#Version}
SetupIconFile=..\crates\rproj-desktop\assets\rproj.ico
DefaultDirName={localappdata}\rproj
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableDirPage=yes
DisableProgramGroupPage=yes
CloseApplications=no
RestartApplications=no
ChangesEnvironment=yes
Uninstallable=no
OutputDir={#OutputDir}
OutputBaseFilename=rproj-{#Version}-windows-x86_64-setup

[Files]
Source: "{#BundleDir}\*"; DestDir: "{tmp}\rproj-bundle"; Flags: recursesubdirs deleteafterinstall
Source: "{#LauncherDir}\rproj.exe"; DestDir: "{tmp}\rproj-launchers"; Flags: deleteafterinstall
Source: "{#LauncherDir}\rproj-desktop.exe"; DestDir: "{tmp}\rproj-launchers"; Flags: deleteafterinstall
Source: "activate-windows-install.ps1"; Flags: dontcopy

[Run]
Filename: "{app}\bin\rproj-desktop.exe"; Description: "Open rproj Desktop"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  Arguments: String;
  ExitCode: Integer;
  PathWarning: TArrayOfString;
begin
  if CurStep <> ssPostInstall then
    Exit;
  ExtractTemporaryFile('activate-windows-install.ps1');
  Arguments := '-NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' +
    ExpandConstant('{tmp}\activate-windows-install.ps1') + '" -Root "' +
    ExpandConstant('{localappdata}\rproj') + '" -Bundle "' +
    ExpandConstant('{tmp}\rproj-bundle') + '" -Launchers "' +
    ExpandConstant('{tmp}\rproj-launchers') + '" -Version "{#Version}" -RegisterUserPath';
  if (not Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
      Arguments, '', SW_HIDE, ewWaitUntilTerminated, ExitCode)) or (ExitCode <> 0) then
    RaiseException('rproj could not activate the new version. See install-error.txt in the managed rproj folder.');
  if (not WizardSilent) and
     LoadStringsFromFile(ExpandConstant('{localappdata}\rproj\path-warning.txt'), PathWarning) and
     (GetArrayLength(PathWarning) > 0) then
    MsgBox(PathWarning[0], mbInformation, MB_OK);
end;
