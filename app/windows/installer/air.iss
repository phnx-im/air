; Installer of the Windows direct download, built with Inno Setup 7.
;
;   iscc /DAppVersion=0.25.0 /DBuildNumber=1450 /DArch=x64
;        /DSourceDir=<release dir> /DOutputDir=<dir> air.iss
;
; WinSparkle runs it for updates with /VERYSILENT /SUPPRESSMSGBOXES
; /NORESTART /LAUNCH=1, see the appcast in xtask/src/publish_appcast.rs.

#ifndef AppVersion
  #error Pass the app version with /DAppVersion=<version>
#endif
#ifndef BuildNumber
  #error Pass the build number with /DBuildNumber=<build>
#endif
#ifndef Arch
  #error Pass the target architecture with /DArch=<x64|arm64>
#endif
#if Arch == "x64"
  ; Also matches Arm64 Windows 11, which runs x64 apps emulated.
  #define ArchIdentifier "x64compatible"
#elif Arch == "arm64"
  #define ArchIdentifier "arm64"
#else
  #error /DArch must be x64 or arm64
#endif
#ifndef SourceDir
  #error Pass the Flutter release dir with /DSourceDir=<dir>
#endif
#ifndef OutputDir
  #define OutputDir "."
#endif

[Setup]
; Never change the AppId. A new installer upgrades an install with the same
; AppId, whatever its arch.
AppId={{2BEB23EB-8FC4-4C36-80C1-2A179A319CEB}
AppName=Air
AppVersion={#AppVersion}
AppVerName=Air {#AppVersion}
AppPublisher=Phoenix R&D GmbH
AppPublisherURL=https://air.ms
VersionInfoVersion={#AppVersion}.{#BuildNumber}
; Per user by default. Admins pick a machine-wide install in the dialog or
; with /ALLUSERS.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\Air
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed={#ArchIdentifier}
ArchitecturesInstallIn64BitMode={#ArchIdentifier}
MinVersion=10.0
OutputDir={#OutputDir}
OutputBaseFilename=Air-{#AppVersion}-{#BuildNumber}-{#Arch}-Setup
SetupIconFile=..\runner\resources\app_icon.ico
UninstallDisplayIcon={app}\air.exe
UninstallDisplayName=Air
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Files]
; The release dir of `flutter build windows`, with the VC++ runtime DLLs
; copied in by CI.
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
; Toast notifications need the AppUserModelID registered on the shortcut.
Name: "{autoprograms}\Air"; Filename: "{app}\air.exe"; AppUserModelID: "ms.air.Air"

[Run]
Filename: "{app}\air.exe"; Description: "{cm:LaunchProgram,Air}"; Flags: nowait postinstall skipifsilent
; Restarts the app after an update, as the user who ran it.
Filename: "{app}\air.exe"; Flags: nowait runasoriginaluser; Check: LaunchAfterUpdate

[Code]
function LaunchAfterUpdate: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:LAUNCH|0}') = '1');
end;
