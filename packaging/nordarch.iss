#ifndef MyAppVersion
  #define MyAppVersion "1.0.0"
#endif

[Setup]
AppId={{9A6E8C2F-4B5D-4E81-A193-7C4E5D2F10A6}
AppName=NordArch
AppVersion={#MyAppVersion}
AppPublisher=NordArch
AppVerName=NordArch {#MyAppVersion}
DefaultDirName={autopf}\NordArch
DisableDirPage=no
DefaultGroupName=NordArch
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
SetupIconFile=nordarch.ico
UninstallDisplayIcon={app}\nordarch-app.exe
UninstallDisplayName=NordArch
ChangesEnvironment=yes
OutputDir=..\dist
OutputBaseFilename=NordArch-Setup-{#MyAppVersion}-x64

[Languages]
Name: "swedish"; MessagesFile: "compiler:Languages\Swedish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "addtopath"; Description: "Lägg till NordArch i användarens PATH (för terminal och AI-agenter)"
Name: "desktopicon"; Description: "Skapa skrivbordsgenväg"; Flags: unchecked

[Files]
Source: "..\target\release\nordarch.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\nordarch-app.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.sv.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\NordArch"; Filename: "{app}\nordarch-app.exe"; IconFilename: "{app}\nordarch-app.exe"; Comment: "NordArch — Stadsplan för kodarkitektur"
Name: "{autodesktop}\NordArch"; Filename: "{app}\nordarch-app.exe"; IconFilename: "{app}\nordarch-app.exe"; Tasks: desktopicon; Comment: "NordArch — Stadsplan för kodarkitektur"

[Run]
Filename: "{app}\nordarch-app.exe"; Description: "Starta NordArch nu"; Flags: nowait postinstall skipifsilent unchecked

[Code]
function NormalizeDir(const S: String): String;
begin
  Result := Trim(S);
  while (Length(Result) > 3) and ((Result[Length(Result)] = '\') or (Result[Length(Result)] = '/')) do
    Delete(Result, Length(Result), 1);
end;

function PathContainsDir(const PathValue, Dir: String): Boolean;
var
  Rest, Entry, Target: String;
  SepPos: Integer;
begin
  Result := False;
  Target := NormalizeDir(Dir);
  Rest := PathValue;
  while Length(Rest) > 0 do
  begin
    SepPos := Pos(';', Rest);
    if SepPos > 0 then
    begin
      Entry := Copy(Rest, 1, SepPos - 1);
      Delete(Rest, 1, SepPos);
    end
    else
    begin
      Entry := Rest;
      Rest := '';
    end;
    if CompareText(NormalizeDir(Entry), Target) = 0 then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

procedure AddToUserPath(const Dir: String);
var
  CurrentPath, NewPath, CleanDir: String;
begin
  CleanDir := NormalizeDir(Dir);
  if CleanDir = '' then
    Exit;
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', CurrentPath) then
    CurrentPath := '';
  if PathContainsDir(CurrentPath, CleanDir) then
    Exit;
  if CurrentPath = '' then
    NewPath := CleanDir
  else if CurrentPath[Length(CurrentPath)] = ';' then
    NewPath := CurrentPath + CleanDir
  else
    NewPath := CurrentPath + ';' + CleanDir;
  RegWriteExpandStringValue(HKCU, 'Environment', 'Path', NewPath);
end;

procedure RemoveFromUserPath(const Dir: String);
var
  CurrentPath, Rest, Entry, NewPath, Target: String;
  SepPos: Integer;
  Changed: Boolean;
begin
  Target := NormalizeDir(Dir);
  if Target = '' then
    Exit;
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', CurrentPath) then
    Exit;
  Rest := CurrentPath;
  NewPath := '';
  Changed := False;
  while Length(Rest) > 0 do
  begin
    SepPos := Pos(';', Rest);
    if SepPos > 0 then
    begin
      Entry := Copy(Rest, 1, SepPos - 1);
      Delete(Rest, 1, SepPos);
    end
    else
    begin
      Entry := Rest;
      Rest := '';
    end;
    if CompareText(NormalizeDir(Entry), Target) = 0 then
      Changed := True
    else if Trim(Entry) <> '' then
    begin
      if NewPath <> '' then
        NewPath := NewPath + ';';
      NewPath := NewPath + Entry;
    end;
  end;
  if Changed then
    RegWriteExpandStringValue(HKCU, 'Environment', 'Path', NewPath);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    AddToUserPath(ExpandConstant('{app}'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RemoveFromUserPath(ExpandConstant('{app}'));
end;
