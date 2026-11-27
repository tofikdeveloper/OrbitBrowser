[Code]
function RuntimeInstalled: Boolean;
var Version: String;
begin
  Result := (RegQueryStringValue(HKLM32,'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}','pv',Version) and (Version <> '') and (Version <> '0.0.0.0')) or
    (RegQueryStringValue(HKCU32,'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}','pv',Version) and (Version <> '') and (Version <> '0.0.0.0'));
end;

<event('InitializeWizard')>
procedure ShowRequirementsNote;
begin
  if not RuntimeInstalled then
    WizardForm.WelcomeLabel2.Caption := CustomMessage('WelcomeText') + #13#10#13#10 + CustomMessage('RuntimeNote');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var Code: Integer;
begin
  Result := '';
  Code := 0;
  if RuntimeInstalled then begin
    Log('OrbitRuntime=present; no download or runtime installation');
    exit;
  end;
#ifdef OrbitTestBuild
  { A QA build never changes a shared runtime. }
  Result := CustomMessage('RuntimeError');
#else
  WizardForm.PreparingLabel.Caption := CustomMessage('RuntimePreparing');
  ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
  if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'),'/silent /install','',SW_HIDE,ewWaitUntilTerminated,Code) then
    Result := CustomMessage('RuntimeError')
  else if (Code <> 0) or not RuntimeInstalled then
    Result := CustomMessage('RuntimeError');
  Log(Format('OrbitRuntime=result %d',[Code]));
#endif
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var Command, Registered: String;
begin
#ifndef OrbitTestBuild
  if CurUninstallStep = usPostUninstall then begin
    { Remove browser registration only if it still points to this installation. }
    if RegQueryStringValue(HKCU,'Software\Classes\OrbitBrowser.URL\shell\open\command','',Command) and
       (CompareText(Command, '"'+ExpandConstant('{app}\Orbit.exe')+'" "%1"') = 0) then begin
      RegDeleteKeyIncludingSubkeys(HKCU,'Software\Classes\OrbitBrowser.URL');
      RegDeleteKeyIncludingSubkeys(HKCU,'Software\OrbitBrowser\Capabilities');
      if RegQueryStringValue(HKCU,'Software\RegisteredApplications','Orbit',Registered) and
         (CompareText(Registered,'Software\OrbitBrowser\Capabilities') = 0) then
        RegDeleteValue(HKCU,'Software\RegisteredApplications','Orbit');
    end;
    { Profiles in LocalAppData\OrbitRust and shared components are retained. }
  end;
#endif
end;
