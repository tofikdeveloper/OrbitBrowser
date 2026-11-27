[Code]
var
  Sidebar, OrbitProgress: TBitmapImage;
  BrandTitle, BrandSubtitle, SideNote, VersionLabel, ProgressNumber: TNewStaticText;
  StepLabels: array[0..2] of TNewStaticText;
  LastPercent: Integer;
#ifdef OrbitTestBuild
  PreviewButton: TNewButton;
#endif

function RGBColor(R, G, B: Integer): TColor;
begin
  Result := R or (G shl 8) or (B shl 16);
end;

function AddLabel(Parent: TWinControl; X, Y, W, H, Size: Integer; Text: String; Color: TColor): TNewStaticText;
begin
  Result := TNewStaticText.Create(WizardForm);
  Result.Parent := Parent;
  Result.SetBounds(ScaleX(X), ScaleY(Y), ScaleX(W), ScaleY(H));
  Result.AutoSize := False;
  Result.WordWrap := True;
  Result.Caption := Text;
  Result.Font.Name := 'Segoe UI';
  Result.Font.Size := Size;
  Result.Font.Color := Color;
end;

procedure PaintProgress(Percent: Integer);
var
  X, Y, W, H, Filled, Edge, R, G, B: Integer;
  P: Double;
  C: TCanvas;
  Area: TRect;
begin
  if not Assigned(OrbitProgress) then exit;
  if Percent < 0 then Percent := 0;
  if Percent > 100 then Percent := 100;
  W := OrbitProgress.Width;
  H := OrbitProgress.Height;
  if (W = 0) or (H = 0) then exit;
  OrbitProgress.Bitmap.Width := W;
  OrbitProgress.Bitmap.Height := H;
  C := OrbitProgress.Bitmap.Canvas;
  C.Brush.Color := RGBColor(25,28,36);
  Area.Left := 0; Area.Top := 0; Area.Right := W; Area.Bottom := H;
  C.FillRect(Area);
  C.Brush.Color := RGBColor(43,48,62);
  C.Pen.Color := C.Brush.Color;
  C.RoundRect(0,0,W,H,H,H);
  Filled := Round(W * (Percent / 100.0));
  for X := 0 to Filled - 1 do begin
    P := X * 1.0 / Filled;
    if P < 0.55 then begin
      R := Round(88 + 71 * P / 0.55);
      G := Round(130 - 15 * P / 0.55);
      B := Round(255 - 10 * P / 0.55);
    end else begin
      R := Round(159 - 62 * (P - 0.55) / 0.45);
      G := Round(115 + 91 * (P - 0.55) / 0.45);
      B := Round(245 - 17 * (P - 0.55) / 0.45);
    end;
    Edge := H div 2;
    if X < Edge then Y := Round(Edge - Sqrt(Edge * Edge - (Edge - X) * (Edge - X)))
    else if X > Filled - Edge then Y := Round(Edge - Sqrt(Edge * Edge - (X - Filled + Edge) * (X - Filled + Edge)))
    else Y := 0;
    C.Pen.Color := RGBColor(R,G,B);
    C.MoveTo(X,Y);
    C.LineTo(X,H-Y);
  end;
  OrbitProgress.Invalidate;
  ProgressNumber.Caption := IntToStr(Percent) + '%';
end;

#ifdef OrbitTestBuild
procedure ShowGradientPreview(Sender: TObject);
begin
  PreviewButton.Visible := False;
  OrbitProgress.Parent := WizardForm.WelcomePage;
  ProgressNumber.Parent := WizardForm.WelcomePage;
  OrbitProgress.Left := ScaleX(32);
  OrbitProgress.Top := ScaleY(350);
  ProgressNumber.Left := ScaleX(32);
  ProgressNumber.Top := ScaleY(376);
  PaintProgress(62);
end;
#endif

procedure InitializeWizard;
var
  W, H, RightW, BodyW, I: Integer;
begin
  WizardForm.Caption := '{#AppName}';
  WizardForm.ClientWidth := ScaleX(800);
  WizardForm.ClientHeight := ScaleY(510);
  W := WizardForm.ClientWidth;
  H := WizardForm.ClientHeight;
  RightW := W - ScaleX(240);
  BodyW := RightW - ScaleX(64);
  WizardForm.Color := RGBColor(25,28,36);
  WizardForm.OuterNotebook.SetBounds(ScaleX(240),0,RightW,H-ScaleY(76));
  WizardForm.InnerNotebook.SetBounds(ScaleX(32),ScaleY(95),BodyW,H-ScaleY(190));
  WizardForm.MainPanel.SetBounds(0,0,RightW,ScaleY(83));
  WizardForm.PageNameLabel.SetBounds(ScaleX(32),ScaleY(29),BodyW,ScaleY(24));
  WizardForm.PageNameLabel.Font.Size := 15;
  WizardForm.PageDescriptionLabel.SetBounds(ScaleX(32),ScaleY(60),BodyW,ScaleY(30));
  WizardForm.WizardSmallBitmapImage.Visible := False;
  WizardForm.WizardBitmapImage.Visible := False;
  WizardForm.WizardBitmapImage2.Visible := False;
  WizardForm.Bevel.Visible := False;
  WizardForm.Bevel1.Visible := False;
  WizardForm.BeveledLabel.Visible := False;
  WizardForm.WelcomeLabel1.SetBounds(ScaleX(32),ScaleY(75),BodyW,ScaleY(78));
  WizardForm.WelcomeLabel1.Font.Size := 23;
  WizardForm.WelcomeLabel1.Font.Style := [];
  WizardForm.WelcomeLabel1.Caption := CustomMessage('WelcomeTitle');
  WizardForm.WelcomeLabel2.SetBounds(ScaleX(32),ScaleY(185),BodyW,ScaleY(160));
  WizardForm.WelcomeLabel2.Caption := CustomMessage('WelcomeText');
  WizardForm.WelcomeLabel2.Font.Size := 10;
  WizardForm.WelcomeLabel2.Font.Color := RGBColor(177,187,207);
  WizardForm.FinishedHeadingLabel.SetBounds(ScaleX(32),ScaleY(75),BodyW,ScaleY(78));
  WizardForm.FinishedHeadingLabel.Font.Size := 23;
  WizardForm.FinishedHeadingLabel.Font.Style := [];
  WizardForm.FinishedHeadingLabel.Caption := CustomMessage('InstalledTitle');
  WizardForm.FinishedLabel.SetBounds(ScaleX(32),ScaleY(178),BodyW,ScaleY(85));
  WizardForm.FinishedLabel.Caption := CustomMessage('InstalledText');
  WizardForm.FinishedLabel.Font.Size := 10;
  WizardForm.RunList.SetBounds(ScaleX(32),ScaleY(291),BodyW,ScaleY(70));
  WizardForm.SelectDirLabel.Visible := False;
  WizardForm.SelectDirBitmapImage.Visible := False;
  WizardForm.SelectDirBrowseLabel.SetBounds(0,ScaleY(18),BodyW,ScaleY(48));
  WizardForm.SelectDirBrowseLabel.Caption := CustomMessage('DirectoryHelp');
  WizardForm.DirEdit.Top := ScaleY(92);
  WizardForm.DirEdit.Height := ScaleY(30);
  WizardForm.DirBrowseButton.Top := WizardForm.DirEdit.Top;
  WizardForm.DirBrowseButton.Height := WizardForm.DirEdit.Height;
  WizardForm.DirBrowseButton.Left := BodyW - WizardForm.DirBrowseButton.Width;
  WizardForm.DirEdit.Width := BodyW - WizardForm.DirBrowseButton.Width - ScaleX(12);
  WizardForm.DiskSpaceLabel.Top := ScaleY(158);
  WizardForm.DiskSpaceLabel.Width := BodyW;
  WizardForm.TasksList.SetBounds(0,ScaleY(65),BodyW,ScaleY(160));
  WizardForm.SelectTasksLabel.SetBounds(0,ScaleY(18),BodyW,ScaleY(48));
  WizardForm.SelectTasksLabel.Caption := CustomMessage('ShortcutsHelp');
  WizardForm.StatusLabel.SetBounds(0,ScaleY(51),BodyW,ScaleY(28));
  WizardForm.FilenameLabel.SetBounds(0,ScaleY(177),BodyW,ScaleY(44));
  WizardForm.FilenameLabel.Font.Size := 8;
  WizardForm.ProgressGauge.Visible := False;
  OrbitProgress := TBitmapImage.Create(WizardForm);
  OrbitProgress.Parent := WizardForm.InstallingPage;
  OrbitProgress.SetBounds(0,ScaleY(112),BodyW,ScaleY(14));
  ProgressNumber := AddLabel(WizardForm.InstallingPage,0,139,460,28,11,'0%',RGBColor(196,204,228));
  PaintProgress(0);
  WizardForm.NextButton.SetBounds(W-ScaleX(160),H-ScaleY(56),ScaleX(128),ScaleY(34));
  WizardForm.BackButton.SetBounds(W-ScaleX(270),H-ScaleY(56),ScaleX(96),ScaleY(34));
  WizardForm.CancelButton.SetBounds(ScaleX(272),H-ScaleY(56),ScaleX(96),ScaleY(34));
  ExtractTemporaryFile('sidebar.png');
  Sidebar := TBitmapImage.Create(WizardForm);
  Sidebar.Parent := WizardForm;
  Sidebar.SetBounds(0,0,ScaleX(240),H);
  Sidebar.Stretch := True;
  Sidebar.PngImage.LoadFromFile(ExpandConstant('{tmp}\sidebar.png'));
  BrandTitle := AddLabel(WizardForm,37,103,180,40,22,'orbit',clWhite);
  BrandSubtitle := AddLabel(WizardForm,39,148,170,22,9,'BROWSER',RGBColor(160,178,219));
  SideNote := AddLabel(WizardForm,37,450,177,38,9,CustomMessage('SideNote'),RGBColor(183,197,229));
  VersionLabel := AddLabel(WizardForm,39,184,170,18,8,'{#AppVersion}  /  Windows 64-bit',RGBColor(141,158,197));
  for I := 0 to 2 do begin
    StepLabels[I] := AddLabel(WizardForm,39,247+I*39,170,25,9,'',RGBColor(151,167,202));
  end;
  StepLabels[0].Caption := '01   '+CustomMessage('StepLocation');
  StepLabels[1].Caption := '02   '+CustomMessage('StepShortcuts');
  StepLabels[2].Caption := '03   '+CustomMessage('StepInstall');
#ifdef OrbitTestBuild
  { A paint-only QA preview. It never starts installation. }
  PreviewButton := TNewButton.Create(WizardForm);
  PreviewButton.Parent := WizardForm.WelcomePage;
  PreviewButton.SetBounds(ScaleX(32),ScaleY(350),ScaleX(185),ScaleY(30));
  PreviewButton.Caption := 'Preview progress (QA)';
  PreviewButton.OnClick := @ShowGradientPreview;
#endif
end;

procedure CurPageChanged(CurPageID: Integer);
var I, Active: Integer;
begin
  Active := -1;
  if CurPageID = wpSelectDir then begin
    Active := 0;
    WizardForm.PageNameLabel.Caption := CustomMessage('StepLocation');
    WizardForm.PageDescriptionLabel.Caption := CustomMessage('DirectoryDescription');
  end;
  if CurPageID = wpSelectTasks then begin
    Active := 1;
    WizardForm.PageNameLabel.Caption := CustomMessage('StepShortcuts');
    WizardForm.PageDescriptionLabel.Caption := CustomMessage('ShortcutsDescription');
    WizardForm.NextButton.Caption := CustomMessage('InstallButton');
  end;
  if (CurPageID = wpPreparing) or (CurPageID = wpInstalling) or (CurPageID = wpFinished) then Active := 2;
  for I := 0 to 2 do begin
    if I = Active then begin
      StepLabels[I].Font.Color := clWhite;
      StepLabels[I].Font.Style := [fsBold];
    end else begin
      StepLabels[I].Font.Color := RGBColor(151,167,202);
      StepLabels[I].Font.Style := [];
    end;
  end;
  if CurPageID = wpInstalling then begin
    LastPercent := -1;
    PaintProgress(0);
  end;
  if CurPageID = wpFinished then begin
    WizardForm.FinishedHeadingLabel.Caption := CustomMessage('InstalledTitle');
    WizardForm.FinishedLabel.Caption := CustomMessage('InstalledText');
  end;
end;

procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
var Percent: Integer;
begin
  if MaxProgress <= 0 then exit;
  Percent := Round(CurProgress * 100.0 / MaxProgress);
  if Percent <> LastPercent then begin
    LastPercent := Percent;
    PaintProgress(Percent);
    Log(Format('OrbitProgress=%d/%d (%d%%)',[CurProgress,MaxProgress,Percent]));
  end;
end;
