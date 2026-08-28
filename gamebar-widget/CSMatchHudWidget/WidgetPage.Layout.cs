using System;
using System.Diagnostics;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using Microsoft.Gaming.XboxGameBar;
using Windows.Data.Json;
using Windows.Foundation;
using Windows.Graphics.Display;
using Windows.UI;
using Windows.UI.Xaml;
using Windows.UI.Xaml.Controls;
using Windows.UI.Xaml.Media;
using Windows.UI.Xaml.Media.Animation;
using Windows.UI.Xaml.Navigation;
using Windows.UI.Xaml.Shapes;
using Windows.Web.Http;

namespace CSMatchHudWidget
{
    public sealed partial class WidgetPage
    {
        private const double DesignWidth = 360.0;
        private const double DesignHeight = 236.0;

        private XboxGameBarWidget _widget;
        private readonly List<WidgetModulePlacement> _modulePlacements = new List<WidgetModulePlacement>();
        private string _extendedLayoutFingerprint = string.Empty;
        private string _platformLimit;
        private bool _widgetStateAttached;
        private bool _pageLoaded;
        private bool _runtimeReportInFlight;
        private bool _runtimeReportPending;
        private ulong _layoutRevision;
        private bool _counterStrafingListening;
        private bool _recoilListening;
        private bool _airSyncListening;
        private ulong _lastRecoilRevision = ulong.MaxValue;
        private double _lastRecoilCountsPerPixel = double.NaN;
        private double _lastRecoilStrokeWidth = double.NaN;
        private string _lastRecoilStrokeColor;
        private ulong _lastAirSyncRevision = ulong.MaxValue;
        private int _lastAirAccelCount = -1;
        private Storyboard _airAccelStoryboard;

        private void InitializeExtendedWidgetLayout()
        {
            ResetModulePlacements();
        }

        protected override void OnNavigatedTo(NavigationEventArgs e)
        {
            base.OnNavigatedTo(e);
            _widget = e.Parameter as XboxGameBarWidget;
            if (_pageLoaded)
            {
                AttachWidgetState();
            }
        }

        private void AttachWidgetState()
        {
            _pageLoaded = true;
            if (_widget == null || _widgetStateAttached)
            {
                return;
            }

            TryInitializeWidgetProperty(() => _widget.PinningSupported = true, "pinning");
            TryInitializeWidgetProperty(() => _widget.HorizontalResizeSupported = true, "horizontal resize");
            TryInitializeWidgetProperty(() => _widget.VerticalResizeSupported = true, "vertical resize");
            TryInitializeWidgetProperty(() => _widget.MinWindowSize = new Size(220, 112), "minimum size");
            TryInitializeWidgetProperty(() => _widget.MaxWindowSize = new Size(5120, 2160), "maximum size");
            try
            {
                _widget.ClickThroughEnabledChanged += OnWidgetStateChanged;
                _widget.PinnedChanged += OnWidgetStateChanged;
                _widget.GameBarDisplayModeChanged += OnWidgetStateChanged;
                _widget.RequestedOpacityChanged += OnWidgetStateChanged;
                _widget.VisibleChanged += OnWidgetStateChanged;
                _widget.WindowBoundsChanged += OnWidgetStateChanged;
                _widget.WindowStateChanged += OnWidgetStateChanged;
                _widgetStateAttached = true;
                ApplyWidgetHostState();
            }
            catch (Exception ex)
            {
                Debug.WriteLine($"[CSMatchHudWidget] widget state initialization failed: {ex}");
                _platformLimit = L("Game Bar 状态接口不可用", "Game Bar state API unavailable");
            }

            QueueRuntimeReport();
        }

        private void TryInitializeWidgetProperty(Action action, string name)
        {
            try
            {
                action();
            }
            catch (Exception ex)
            {
                Debug.WriteLine($"[CSMatchHudWidget] {name} initialization failed: {ex}");
                _platformLimit = L("部分 Game Bar 状态接口不可用", "Some Game Bar state APIs are unavailable");
            }
        }

        private void DetachWidgetState()
        {
            _pageLoaded = false;
            if (_widget == null || !_widgetStateAttached)
            {
                return;
            }

            _widget.ClickThroughEnabledChanged -= OnWidgetStateChanged;
            _widget.PinnedChanged -= OnWidgetStateChanged;
            _widget.GameBarDisplayModeChanged -= OnWidgetStateChanged;
            _widget.RequestedOpacityChanged -= OnWidgetStateChanged;
            _widget.VisibleChanged -= OnWidgetStateChanged;
            _widget.WindowBoundsChanged -= OnWidgetStateChanged;
            _widget.WindowStateChanged -= OnWidgetStateChanged;
            _widgetStateAttached = false;
        }

        private void OnWidgetStateChanged(XboxGameBarWidget sender, object args)
        {
            try
            {
                ApplyWidgetHostState();
                ApplyUnifiedWidgetLayout(null);
                QueueRuntimeReport();
            }
            catch (Exception ex)
            {
                Debug.WriteLine($"[CSMatchHudWidget] widget state update failed: {ex}");
                _platformLimit = L("Game Bar 状态更新失败", "Game Bar state update failed");
            }
        }

        private void ApplyWidgetHostState()
        {
            if (_widget == null)
            {
                return;
            }

            WidgetRoot.Opacity = Math.Max(0.15, Math.Min(1.0, _widget.RequestedOpacity));
            UpdateCanvasPresentation();
        }

        private void ApplyExtendedLayoutFromSnapshot(JsonObject root)
        {
            if (!root.TryGetValue("layout", out var layoutValue)
                || layoutValue.ValueType != JsonValueType.Object)
            {
                return;
            }

            var layout = layoutValue.GetObject();
            _layoutRevision = (ulong)Math.Max(0, JsonHelpers.GetNumber(layout, "revision"));
            var nextModules = ParseFrames(JsonHelpers.GetArray(layout, "frames"));
            if (nextModules.Count == 0)
            {
                nextModules = DeriveFramesFromLegacyModules(JsonHelpers.GetArray(layout, "modules"));
            }
            if (nextModules.Count == 0)
            {
                nextModules.AddRange(DefaultModulePlacements());
            }

            var assessmentBackgroundColor = JsonHelpers.GetString(layout, "hudAssessmentBackgroundColor", "#00000000");
            var shootingBackgroundColor = JsonHelpers.GetString(layout, "hudShootingBackgroundColor", "#00000000");
            var recoilBackgroundColor = JsonHelpers.GetString(layout, "recoilTraceHudBackgroundColor", "#00000000");
            var airSyncBackgroundColor = JsonHelpers.GetString(layout, "airStrafeSyncHudBackgroundColor", "#00000000");
            var fingerprint = BuildLayoutFingerprint(nextModules)
                + "|" + assessmentBackgroundColor
                + "|" + shootingBackgroundColor
                + "|" + recoilBackgroundColor
                + "|" + airSyncBackgroundColor;
            if (string.Equals(fingerprint, _extendedLayoutFingerprint, StringComparison.Ordinal))
            {
                return;
            }

            _extendedLayoutFingerprint = fingerprint;
            _assessmentBackgroundColor = assessmentBackgroundColor;
            _shootingBackgroundColor = shootingBackgroundColor;
            _recoilBackgroundColor = recoilBackgroundColor;
            _airSyncBackgroundColor = airSyncBackgroundColor;
            _modulePlacements.Clear();
            _modulePlacements.AddRange(nextModules);
            EnsureRequiredModules();
            ApplyUnifiedWidgetLayout(null);
            ApplyHudBackgroundBrushes();
        }

        private static List<WidgetModulePlacement> ParseFrames(JsonArray frames)
        {
            var result = new List<WidgetModulePlacement>();
            foreach (var value in frames)
            {
                if (value.ValueType != JsonValueType.Object)
                {
                    continue;
                }

                var module = value.GetObject();
                var id = NormalizeTopLevelId(JsonHelpers.GetString(module, "id"));
                if (string.IsNullOrWhiteSpace(id))
                {
                    continue;
                }

                result.Add(new WidgetModulePlacement
                {
                    Id = id,
                    Visible = JsonHelpers.GetBool(module, "visible", true),
                    X = JsonHelpers.GetNumber(module, "x"),
                    Y = JsonHelpers.GetNumber(module, "y"),
                    Width = JsonHelpers.GetNumber(module, "width", 360),
                    Height = JsonHelpers.GetNumber(module, "height", 64),
                    Opacity = Math.Max(0.15, Math.Min(1, JsonHelpers.GetNumber(module, "opacity", 1))),
                    ZIndex = (int)Math.Round(JsonHelpers.GetNumber(module, "zIndex")),
                });
            }
            return MergeById(result);
        }

        private static List<WidgetModulePlacement> DeriveFramesFromLegacyModules(JsonArray modules)
        {
            var parsed = new List<WidgetModulePlacement>();
            foreach (var value in modules)
            {
                if (value.ValueType != JsonValueType.Object)
                {
                    continue;
                }

                var module = value.GetObject();
                var id = JsonHelpers.GetString(module, "id");
                if (string.IsNullOrWhiteSpace(id))
                {
                    continue;
                }

                var width = Math.Max(1, JsonHelpers.GetNumber(module, "width", 360));
                var height = Math.Max(1, JsonHelpers.GetNumber(module, "height", 64));
                parsed.Add(new WidgetModulePlacement
                {
                    Id = id,
                    Visible = JsonHelpers.GetBool(module, "visible", true),
                    X = Clamp01(JsonHelpers.GetNumber(module, "u")) * Math.Max(0, DesignWidth - width),
                    Y = Clamp01(JsonHelpers.GetNumber(module, "v")) * Math.Max(0, DesignHeight - height),
                    Width = width,
                    Height = height,
                    Opacity = Math.Max(0.15, Math.Min(1, JsonHelpers.GetNumber(module, "opacity", 1))),
                    ZIndex = (int)Math.Round(JsonHelpers.GetNumber(module, "zIndex")),
                });
            }

            var assessment = parsed.FirstOrDefault(module => module.Id == "counter-strafing-assessment");
            var shooting = parsed.FirstOrDefault(module => module.Id == "shooting-error");
            var result = parsed
                .Where(module => module.Id == "recoil-trace" || module.Id == "air-strafe-sync" || module.Id == "counter-strafing")
                .ToList();
            if (!result.Any(module => module.Id == "counter-strafing") && (assessment != null || shooting != null))
            {
                var children = new[] { assessment, shooting }.Where(module => module != null).ToList();
                result.Add(new WidgetModulePlacement
                {
                    Id = "counter-strafing",
                    Visible = children.Any(module => module.Visible),
                    X = children.Min(module => module.X),
                    Y = children.Min(module => module.Y),
                    Width = children.Max(module => module.X + module.Width) - children.Min(module => module.X),
                    Height = children.Sum(module => module.Height),
                    Opacity = children.Max(module => module.Opacity),
                    ZIndex = children.Min(module => module.ZIndex),
                });
            }

            return MergeById(result);
        }

        private static List<WidgetModulePlacement> MergeById(IEnumerable<WidgetModulePlacement> modules)
        {
            return modules
                .GroupBy(module => module.Id, StringComparer.Ordinal)
                .Select(group => group.Last())
                .ToList();
        }

        private static string NormalizeTopLevelId(string id)
        {
            if (id == "counter-strafing-assessment" || id == "shooting-error")
            {
                return "counter-strafing";
            }
            if (id == "counter-strafing" || id == "recoil-trace" || id == "air-strafe-sync")
            {
                return id;
            }
            return null;
        }

        private static double Clamp01(double value)
        {
            if (double.IsNaN(value) || double.IsInfinity(value))
            {
                return 0;
            }
            if (value < 0)
            {
                return 0;
            }
            if (value > 1)
            {
                return 1;
            }
            return value;
        }

        private static string CompactKeyLabel(string value, string fallback)
        {
            var label = (value ?? string.Empty).Trim();
            return string.IsNullOrEmpty(label) ? fallback : label;
        }

        private static string BuildLayoutFingerprint(IEnumerable<WidgetModulePlacement> modules)
        {
            var builder = new StringBuilder();
            foreach (var module in modules.OrderBy(value => value.Id, StringComparer.Ordinal))
            {
                builder.Append('|').Append(module.Id)
                    .Append(':').Append(module.Visible)
                    .Append(':').Append(module.X)
                    .Append(':').Append(module.Y)
                    .Append(':').Append(module.Width)
                    .Append(':').Append(module.Height)
                    .Append(':').Append(module.Opacity)
                    .Append(':').Append(module.ZIndex);
            }
            return builder.ToString();
        }

        private void ResetModulePlacements()
        {
            _modulePlacements.Clear();
            _modulePlacements.AddRange(DefaultModulePlacements());
        }

        private static IEnumerable<WidgetModulePlacement> DefaultModulePlacements()
        {
            yield return new WidgetModulePlacement("counter-strafing", 0, 0, 360, 108, 0);
            yield return new WidgetModulePlacement("recoil-trace", 0, 108, 360, 64, 1);
            yield return new WidgetModulePlacement("air-strafe-sync", 0, 172, 360, 64, 2);
        }

        private void EnsureRequiredModules()
        {
            foreach (var fallback in DefaultModulePlacements())
            {
                if (_modulePlacements.All(module => module.Id != fallback.Id))
                {
                    _modulePlacements.Add(fallback);
                }
            }
        }

        private WidgetModulePlacement FindPlacement(string id)
        {
            return _modulePlacements.FirstOrDefault(module => module.Id == id);
        }

        private void ApplyUnifiedWidgetLayout(double? ratioOverride)
        {
            if (ratioOverride.HasValue)
            {
                _assessmentRatio = ClampRatio(ratioOverride.Value);
            }

            ApplyCanvasModuleLayout();
            ApplyCounterStrafingSplit();
            UpdateCanvasPresentation();
            UpdateChartStatsVisibility();
        }

        private void ApplyCanvasModuleLayout()
        {
            var editing = _widget == null || _widget.GameBarDisplayMode == XboxGameBarDisplayMode.Foreground;
            foreach (var placement in _modulePlacements)
            {
                var element = ElementForModule(placement.Id);
                if (element == null)
                {
                    continue;
                }

                var listening = ModuleIsListening(placement.Id);
                element.Visibility = placement.Visible && (editing || listening)
                    ? Visibility.Visible
                    : Visibility.Collapsed;
                element.Width = Math.Max(1, placement.Width);
                element.Height = Math.Max(1, placement.Height);
                element.Clip = new RectangleGeometry
                {
                    Rect = new Rect(0, 0, element.Width, element.Height)
                };
                element.Opacity = 1;
                var content = ContentForModule(placement.Id);
                if (content != null)
                {
                    content.Opacity = placement.Opacity;
                }
                Canvas.SetLeft(element, placement.X);
                Canvas.SetTop(element, placement.Y);
                Canvas.SetZIndex(element, placement.ZIndex);
            }
        }

        private void ApplyCounterStrafingSplit()
        {
            var showAssessment = _showAssessmentChart;
            var showShooting = _showShootingChart;
            if (!showAssessment && !showShooting)
            {
                showAssessment = true;
            }

            AssessmentPanel.Visibility = showAssessment ? Visibility.Visible : Visibility.Collapsed;
            ShootingPanel.Visibility = showShooting ? Visibility.Visible : Visibility.Collapsed;
            if (showAssessment && showShooting)
            {
                if (_assessmentOnTop)
                {
                    Grid.SetRow(AssessmentPanel, 0);
                    Grid.SetRow(ShootingPanel, 1);
                    AssessmentRow.Height = new GridLength(_assessmentRatio, GridUnitType.Star);
                    ShootingRow.Height = new GridLength(1.0 - _assessmentRatio, GridUnitType.Star);
                }
                else
                {
                    Grid.SetRow(ShootingPanel, 0);
                    Grid.SetRow(AssessmentPanel, 1);
                    AssessmentRow.Height = new GridLength(1.0 - _assessmentRatio, GridUnitType.Star);
                    ShootingRow.Height = new GridLength(_assessmentRatio, GridUnitType.Star);
                }
                return;
            }

            if (showAssessment)
            {
                Grid.SetRow(AssessmentPanel, 0);
                AssessmentRow.Height = new GridLength(1, GridUnitType.Star);
                ShootingRow.Height = new GridLength(0);
                return;
            }

            Grid.SetRow(ShootingPanel, 0);
            AssessmentRow.Height = new GridLength(0);
            ShootingRow.Height = new GridLength(1, GridUnitType.Star);
        }

        private Border ElementForModule(string id)
        {
            switch (id)
            {
                case "counter-strafing": return CounterStrafingModule;
                case "recoil-trace": return RecoilModule;
                case "air-strafe-sync": return AirSyncModule;
                default: return null;
            }
        }

        private FrameworkElement ContentForModule(string id)
        {
            switch (id)
            {
                case "counter-strafing": return CounterStrafingContent;
                case "recoil-trace": return RecoilContent;
                case "air-strafe-sync": return AirSyncContent;
                default: return null;
            }
        }

        private void UpdateCanvasPresentation()
        {
            foreach (var placement in _modulePlacements)
            {
                var element = ElementForModule(placement.Id);
                if (element == null)
                {
                    continue;
                }

                element.BorderThickness = new Thickness(0);
                element.BorderBrush = new SolidColorBrush(Colors.Transparent);
                element.Background = BackgroundBrushForModule(placement.Id);
            }
        }

        private void ApplyHudBackgroundBrushes()
        {
            AssessmentPanel.Background = HudDisplayMetrics.BrushFromBackgroundColor(_assessmentBackgroundColor);
            ShootingPanel.Background = HudDisplayMetrics.BrushFromBackgroundColor(_shootingBackgroundColor);
            RecoilModule.Background = BackgroundBrushForModule("recoil-trace");
            AirSyncModule.Background = BackgroundBrushForModule("air-strafe-sync");
            CounterStrafingModule.Background = new SolidColorBrush(Colors.Transparent);
        }

        private Brush BackgroundBrushForModule(string id)
        {
            switch (id)
            {
                case "counter-strafing":
                    return HudDisplayMetrics.BrushFromBackgroundColor(_assessmentBackgroundColor);
                case "recoil-trace":
                    return HudDisplayMetrics.BrushFromBackgroundColor(_recoilBackgroundColor);
                case "air-strafe-sync":
                    return HudDisplayMetrics.BrushFromBackgroundColor(_airSyncBackgroundColor);
                default:
                    return new SolidColorBrush(Colors.Transparent);
            }
        }

        private void OnWidgetRootSizeChanged(object sender, SizeChangedEventArgs e)
        {
            ApplyUnifiedWidgetLayout(null);
            RefreshExtendedVisuals();
            QueueRuntimeReport();
        }

        private void RefreshExtendedVisuals()
        {
            ApplyCanvasModuleLayout();
            if (_lastRoot != null)
            {
                _lastChartFingerprint = default(ChartFingerprint);
                RedrawCharts(_lastRoot);
                ApplyInputAnalysis(_lastRoot, true);
            }
        }

        private void QueueRuntimeReport()
        {
            if (!_pageLoaded)
            {
                return;
            }
            if (_runtimeReportInFlight)
            {
                _runtimeReportPending = true;
                return;
            }
            _ = ReportWidgetRuntimeAsync();
        }

        private async Task ReportWidgetRuntimeAsync()
        {
            if (_runtimeReportInFlight)
            {
                _runtimeReportPending = true;
                return;
            }
            _runtimeReportInFlight = true;
            _runtimeReportPending = false;
            try
            {
                var bounds = _widget != null
                    ? _widget.WindowBounds
                    : new Rect(0, 0, WidgetRoot.ActualWidth, WidgetRoot.ActualHeight);
                var dpiScale = 1.0;
                try
                {
                    dpiScale = DisplayInformation.GetForCurrentView().RawPixelsPerViewPixel;
                }
                catch
                {
                    // A 1.0 fallback still makes the reported logical bounds usable.
                }

                var body = new JsonObject();
                body.SetNamedValue("width", JsonValue.CreateNumberValue(WidgetRoot.ActualWidth));
                body.SetNamedValue("height", JsonValue.CreateNumberValue(WidgetRoot.ActualHeight));
                body.SetNamedValue("dpiScale", JsonValue.CreateNumberValue(dpiScale));
                body.SetNamedValue("x", JsonValue.CreateNumberValue(bounds.X));
                body.SetNamedValue("y", JsonValue.CreateNumberValue(bounds.Y));
                body.SetNamedValue("pinned", JsonValue.CreateBooleanValue(_widget != null && _widget.Pinned));
                body.SetNamedValue("clickThrough", JsonValue.CreateBooleanValue(_widget != null && _widget.ClickThroughEnabled));
                body.SetNamedValue("mode", JsonValue.CreateStringValue("panel"));
                body.SetNamedValue("layoutRevision", JsonValue.CreateNumberValue(_layoutRevision));
                if (!string.IsNullOrWhiteSpace(_platformLimit))
                {
                    body.SetNamedValue("platformLimit", JsonValue.CreateStringValue(_platformLimit));
                }

                var content = new HttpStringContent(
                    body.Stringify(),
                    Windows.Storage.Streams.UnicodeEncoding.Utf8,
                    "application/json");
                await _httpClient.PostAsync(
                    new Uri(IpcPortDiscovery.GetPrimaryWidgetRuntimeUrl()),
                    content).AsTask();
            }
            catch (Exception ex)
            {
                Debug.WriteLine($"[CSMatchHudWidget] runtime report failed: {ex}");
            }
            finally
            {
                _runtimeReportInFlight = false;
                if (_runtimeReportPending)
                {
                    _runtimeReportPending = false;
                    QueueRuntimeReport();
                }
            }
        }

        private void OnRecoilChartSizeChanged(object sender, SizeChangedEventArgs e)
        {
            if (_lastRoot != null)
            {
                ApplyInputAnalysis(_lastRoot, true);
            }
        }

        private void ApplyInputAnalysis(JsonObject root, bool force)
        {
            ApplyRecoilSnapshot(root, force);
            ApplyAirSyncSnapshot(root, force);
        }

        private bool ModuleIsListening(string id)
        {
            switch (id)
            {
                case "counter-strafing": return _counterStrafingListening;
                case "recoil-trace": return _recoilListening;
                case "air-strafe-sync": return _airSyncListening;
                default: return false;
            }
        }

        private void ApplyRecoilSnapshot(JsonObject root, bool force)
        {
            if (!TryGetObject(root, "recoilTrace", out var snapshot))
            {
                SetRecoilUnavailable();
                return;
            }

            var revision = (ulong)Math.Max(0, JsonHelpers.GetNumber(snapshot, "revision"));
            var countsPerPixel = Math.Max(2, Math.Min(64, JsonHelpers.GetNumber(snapshot, "countsPerPixel", 10)));
            var strokeWidth = Math.Max(0.5, Math.Min(6, JsonHelpers.GetNumber(snapshot, "strokeWidth", 3.5)));
            var strokeColor = JsonHelpers.GetString(snapshot, "strokeColor", "#4ADE80");
            if (!force
                && revision == _lastRecoilRevision
                && countsPerPixel == _lastRecoilCountsPerPixel
                && strokeWidth == _lastRecoilStrokeWidth
                && strokeColor == _lastRecoilStrokeColor)
            {
                return;
            }
            _lastRecoilRevision = revision;
            _lastRecoilCountsPerPixel = countsPerPixel;
            _lastRecoilStrokeWidth = strokeWidth;
            _lastRecoilStrokeColor = strokeColor;

            var active = JsonHelpers.GetBool(snapshot, "active");
            JsonObject record = null;
            if (active)
            {
                TryGetObject(snapshot, "liveTrace", out record);
            }
            if (record == null)
            {
                TryGetObject(snapshot, "lastTrace", out record);
            }

            var currentPoints = record == null
                ? new List<RawTracePoint>()
                : ReadTracePoints(JsonHelpers.GetArray(record, "points"));
            var averagePoints = ReadTracePoints(JsonHelpers.GetArray(snapshot, "averageTrace"));
            DrawRecoilTrace(RecoilChart, currentPoints, averagePoints, active, countsPerPixel, strokeWidth, strokeColor);

            string meta = null;
            if (!JsonHelpers.GetBool(snapshot, "sampleValid", true))
            {
                meta = JsonHelpers.GetString(snapshot, "invalidReason", L("样本已失效", "Invalid sample"));
            }
            else if (currentPoints.Count == 0)
            {
                if (!JsonHelpers.GetBool(snapshot, "listening"))
                {
                    meta = L("记录器未开启", "Recorder stopped");
                }
                else if (TryGetObject(snapshot, "inputDiagnostics", out var diagnostics)
                    && JsonHelpers.GetNumber(diagnostics, "receivedEvents") <= 0)
                {
                    meta = L("未收到 Raw Input", "No Raw Input received");
                }
                else if (!JsonHelpers.GetBool(snapshot, "contextAllowed", true))
                {
                    meta = L("等待 CS2 前台", "Waiting for foreground CS2");
                }
                else
                {
                    meta = L("等待开火", "Waiting for fire");
                }
            }
            RecoilHeader.Visibility = string.IsNullOrEmpty(meta) ? Visibility.Collapsed : Visibility.Visible;
            RecoilMetaText.Text = meta ?? string.Empty;
        }

        private void ApplyAirSyncSnapshot(JsonObject root, bool force)
        {
            if (!TryGetObject(root, "airStrafeSync", out var snapshot))
            {
                SetAirSyncUnavailable();
                return;
            }

            AirKeyAText.Text = CompactKeyLabel(JsonHelpers.GetString(snapshot, "leftKeyLabel", "A"), "A");
            AirKeyATextShadow.Text = AirKeyAText.Text;
            AirKeyDText.Text = CompactKeyLabel(JsonHelpers.GetString(snapshot, "rightKeyLabel", "D"), "D");
            AirKeyDTextShadow.Text = AirKeyDText.Text;

            var revision = (ulong)Math.Max(0, JsonHelpers.GetNumber(snapshot, "revision"));
            if (!force && revision == _lastAirSyncRevision)
            {
                return;
            }
            _lastAirSyncRevision = revision;

            var active = JsonHelpers.GetBool(snapshot, "active");
            var sync = Clamp01(JsonHelpers.GetNumber(snapshot, "currentSyncRate"));
            var coverage = Clamp01(JsonHelpers.GetNumber(snapshot, "currentCoverageRate"));
            var modelVersion = (int)Math.Max(0, JsonHelpers.GetNumber(snapshot, "modelVersion"));
            var coordination = modelVersion >= 2 && snapshot.ContainsKey("currentCoordinationRate")
                ? Clamp01(JsonHelpers.GetNumber(snapshot, "currentCoordinationRate"))
                : coverage > 0 ? Clamp01(sync / coverage) : 0;
            var hasLastRecord = TryGetObject(snapshot, "lastRecord", out var lastRecord);
            var rated = (active && coverage > 0)
                || (hasLastRecord && lastRecord != null && JsonHelpers.GetBool(lastRecord, "rated"));
            var direction = JsonHelpers.GetString(snapshot, "directionState", "idle");
            var elapsed = JsonHelpers.GetNumber(snapshot, "elapsedMs");
            var windowMs = Math.Max(1, JsonHelpers.GetNumber(snapshot, "inferredWindowMs"));
            var sessionSync = Clamp01(JsonHelpers.GetNumber(snapshot, "sessionSyncRate"));
            var sessionCoverage = Clamp01(JsonHelpers.GetNumber(snapshot, "sessionCoverageRate"));
            var sessionCoordination = modelVersion >= 2 && snapshot.ContainsKey("sessionCoordinationRate")
                ? Clamp01(JsonHelpers.GetNumber(snapshot, "sessionCoordinationRate"))
                : sessionCoverage > 0 ? Clamp01(sessionSync / sessionCoverage) : 0;
            var accelCount = (int)Math.Max(0, JsonHelpers.GetNumber(snapshot, "currentAccelCount"));
            var progress = active
                ? Clamp01(elapsed / windowMs)
                : hasLastRecord ? 1 : 0;
            var syncText = rated ? $"{coordination * 100:F0}%" : "—";
            var sessionText = sessionCoverage > 0 ? $"{sessionCoordination * 100:F0}%" : "—";
            var quality = rated
                ? (coordination >= 0.9 ? "perfect" : coordination >= 0.8 ? "good" : coordination >= 0.6 ? "ok" : "poor")
                : "idle";

            AirSyncRateText.Text = syncText;
            AirSyncRateText.Foreground = SyncBrush(quality);
            ApplyStrafeKey(AirKeyA, AirKeyAText, AirKeyAChevron, StrafeTone(direction, "A"));
            ApplyStrafeKey(AirKeyD, AirKeyDText, AirKeyDChevron, StrafeTone(direction, "D"));
            SetChevron(AirKeyAChevron, MouseSideOn(direction, "left"));
            SetChevron(AirKeyDChevron, MouseSideOn(direction, "right"));
            SetBarProgress(AirBarFillCol, AirBarRestCol, progress);
            AirBarFill.Background = AirFillBrush(direction, active, quality);
            ApplyAirAccelCombo(accelCount);
            AirMetaText.Text = $"{L("推算有效", "Est. effective")} {sync * 100:F0}%  ·  {L("会话协调", "Session coord.")} {sessionText}";
        }

        private void ApplyAirAccelCombo(int accelCount)
        {
            var show = accelCount > 0;
            AirAccelText.Text = show ? $"×{accelCount} {L("加速", "accels")}" : string.Empty;
            AirAccelText.Visibility = show ? Visibility.Visible : Visibility.Collapsed;
            if (show && _lastAirAccelCount >= 0 && accelCount > _lastAirAccelCount)
            {
                PlayAirAccelPop();
            }
            _lastAirAccelCount = accelCount;
        }

        private void PlayAirAccelPop()
        {
            if (_airAccelStoryboard != null)
            {
                _airAccelStoryboard.Stop();
                _airAccelStoryboard = null;
            }

            AirAccelScale.ScaleX = 1.55;
            AirAccelScale.ScaleY = 1.55;
            var easing = new BackEase { Amplitude = 0.55, EasingMode = EasingMode.EaseOut };
            var sb = new Storyboard();
            sb.Children.Add(CreateDoubleAnimation(AirAccelScale, "ScaleX", 1.55, 1, TimeSpan.FromMilliseconds(220), easing));
            sb.Children.Add(CreateDoubleAnimation(AirAccelScale, "ScaleY", 1.55, 1, TimeSpan.FromMilliseconds(220), easing));
            _airAccelStoryboard = sb;
            sb.Begin();
        }

        private static string StrafeTone(string direction, string key)
        {
            if (direction == "bothKeys") return "conflict";
            if (key == "A")
            {
                if (direction == "leftMatched") return "matched";
                if (direction == "rightOpposed") return "opposed";
                return "idle";
            }
            if (direction == "rightMatched") return "matched";
            if (direction == "leftOpposed") return "opposed";
            return "idle";
        }

        private static bool MouseSideOn(string direction, string side)
        {
            return side == "left"
                ? direction == "leftMatched" || direction == "leftOpposed"
                : direction == "rightMatched" || direction == "rightOpposed";
        }

        private static void ApplyStrafeKey(Border border, TextBlock label, Path chevron, string tone)
        {
            Color background;
            Color foreground;
            switch (tone)
            {
                case "matched":
                    background = Color.FromArgb(0x2E, 0x34, 0xD3, 0x99);
                    foreground = Color.FromArgb(0xFF, 0xEC, 0xFD, 0xF5);
                    break;
                case "opposed":
                case "conflict":
                    background = Color.FromArgb(0x2E, 0xF8, 0x71, 0x71);
                    foreground = Color.FromArgb(0xFF, 0xFE, 0xF2, 0xF2);
                    break;
                default:
                    background = Colors.Transparent;
                    foreground = Color.FromArgb(0xC9, 0xF8, 0xFA, 0xFC);
                    break;
            }
            border.Background = new SolidColorBrush(background);
            label.Foreground = new SolidColorBrush(foreground);
            chevron.Stroke = new SolidColorBrush(foreground);
        }

        private static void SetChevron(Path chevron, bool on)
        {
            chevron.Opacity = on ? 0.92 : 0.28;
        }

        private static void SetBarProgress(ColumnDefinition fill, ColumnDefinition rest, double progress)
        {
            var clamped = Clamp01(progress);
            fill.Width = new GridLength(clamped, GridUnitType.Star);
            rest.Width = new GridLength(1 - clamped, GridUnitType.Star);
        }

        private static Brush SyncBrush(string quality)
        {
            switch (quality)
            {
                case "perfect": return new SolidColorBrush(Color.FromArgb(0xFF, 0x5E, 0xEA, 0xD4));
                case "good": return new SolidColorBrush(Color.FromArgb(0xFF, 0x4A, 0xDE, 0x80));
                case "ok": return new SolidColorBrush(Color.FromArgb(0xFF, 0xFB, 0xBF, 0x24));
                case "poor": return new SolidColorBrush(Color.FromArgb(0xFF, 0xFF, 0x78, 0x75));
                default: return new SolidColorBrush(Color.FromArgb(0x8C, 0xF8, 0xFA, 0xFC));
            }
        }

        private static Brush AirFillBrush(string direction, bool active, string quality)
        {
            if (!active)
            {
                if (quality == "poor") return new SolidColorBrush(Color.FromArgb(0xFF, 0xFF, 0x4D, 0x4F));
                if (quality == "ok" || quality == "good" || quality == "perfect")
                {
                    return new SolidColorBrush(Color.FromArgb(0xFF, 0x34, 0xD3, 0x99));
                }
                return new SolidColorBrush(Color.FromArgb(0xB3, 0x94, 0xA3, 0xB8));
            }
            if (direction == "leftMatched" || direction == "rightMatched")
            {
                return new SolidColorBrush(Color.FromArgb(0xFF, 0x34, 0xD3, 0x99));
            }
            if (direction == "leftOpposed" || direction == "rightOpposed" || direction == "bothKeys")
            {
                return new SolidColorBrush(Color.FromArgb(0xFF, 0xFF, 0x4D, 0x4F));
            }
            return new SolidColorBrush(Color.FromArgb(0xFF, 0xFB, 0xBF, 0x24));
        }

        private void DrawRecoilTrace(
            Canvas canvas,
            IReadOnlyList<RawTracePoint> current,
            IReadOnlyList<RawTracePoint> average,
            bool active,
            double countsPerPixel,
            double strokeWidth,
            string strokeColor)
        {
            canvas.Children.Clear();
            if (canvas.ActualWidth < 2 || canvas.ActualHeight < 2 || (current.Count == 0 && average.Count == 0))
            {
                return;
            }

            canvas.Clip = new RectangleGeometry { Rect = new Rect(0, 0, canvas.ActualWidth, canvas.ActualHeight) };
            var origin = new Point(canvas.ActualWidth / 2.0, canvas.ActualHeight * 0.15);
            Func<RawTracePoint, Point> project = point => new Point(
                origin.X + point.X / countsPerPixel,
                origin.Y + point.Y / countsPerPixel);
            var axisBrush = new SolidColorBrush(Color.FromArgb(0x30, 0xFF, 0xFF, 0xFF));
            canvas.Children.Add(new Line { X1 = 0, X2 = canvas.ActualWidth, Y1 = origin.Y, Y2 = origin.Y, Stroke = axisBrush, StrokeThickness = 1 });
            canvas.Children.Add(new Line { X1 = origin.X, X2 = origin.X, Y1 = 0, Y2 = canvas.ActualHeight, Stroke = axisBrush, StrokeThickness = 1 });

            var currentColor = ParseTraceColor(strokeColor, active ? (byte)0xB0 : (byte)0xFF);
            if (average.Count > 0)
            {
                var averageLine = CreateTracePolyline(
                    average,
                    project,
                    Color.FromArgb(0x73, currentColor.R, currentColor.G, currentColor.B),
                    Math.Max(0.5, strokeWidth * 0.75));
                averageLine.StrokeDashArray = new DoubleCollection { 4, 4 };
                canvas.Children.Add(averageLine);
            }
            if (current.Count > 0)
            {
                canvas.Children.Add(CreateTracePolyline(current, project, currentColor, strokeWidth));
            }
        }

        private static Color ParseTraceColor(string value, byte alpha)
        {
            var hex = (value ?? string.Empty).Trim();
            if (hex.StartsWith("#", StringComparison.Ordinal))
            {
                hex = hex.Substring(1);
            }
            if (hex.Length == 3)
            {
                hex = string.Concat(hex[0], hex[0], hex[1], hex[1], hex[2], hex[2]);
            }
            if (hex.Length == 6
                && byte.TryParse(hex.Substring(0, 2), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var r)
                && byte.TryParse(hex.Substring(2, 2), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var g)
                && byte.TryParse(hex.Substring(4, 2), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var b))
            {
                return Color.FromArgb(alpha, r, g, b);
            }
            return Color.FromArgb(alpha, 0xF8, 0xFA, 0xFC);
        }

        private static Polyline CreateTracePolyline(
            IEnumerable<RawTracePoint> points,
            Func<RawTracePoint, Point> project,
            Color color,
            double thickness)
        {
            var line = new Polyline
            {
                Stroke = new SolidColorBrush(color),
                StrokeThickness = thickness,
                StrokeLineJoin = PenLineJoin.Round,
            };
            foreach (var point in points)
            {
                line.Points.Add(project(point));
            }
            return line;
        }

        private static List<RawTracePoint> ReadTracePoints(JsonArray values)
        {
            var points = new List<RawTracePoint>((int)values.Count);
            foreach (var value in values)
            {
                if (value.ValueType != JsonValueType.Object)
                {
                    continue;
                }
                var point = value.GetObject();
                points.Add(new RawTracePoint(
                    JsonHelpers.GetNumber(point, "x"),
                    JsonHelpers.GetNumber(point, "y")));
            }
            return points;
        }

        private static bool TryGetObject(JsonObject parent, string name, out JsonObject result)
        {
            result = null;
            if (!parent.TryGetValue(name, out var value) || value.ValueType != JsonValueType.Object)
            {
                return false;
            }
            result = value.GetObject();
            return true;
        }

        private void SetRecoilUnavailable()
        {
            RecoilChart.Children.Clear();
            RecoilHeader.Visibility = Visibility.Visible;
            RecoilMetaText.Text = L("当前主程序暂不支持", "Unavailable with the current desktop app");
        }

        private void SetAirSyncUnavailable()
        {
            ResetAirSyncVisuals();
            AirMetaText.Text = L("当前主程序暂不支持", "Unavailable with the current desktop app");
        }

        private void ResetAirSyncVisuals()
        {
            AirSyncRateText.Text = "—";
            AirSyncRateText.Foreground = SyncBrush("idle");
            ApplyStrafeKey(AirKeyA, AirKeyAText, AirKeyAChevron, "idle");
            ApplyStrafeKey(AirKeyD, AirKeyDText, AirKeyDChevron, "idle");
            SetChevron(AirKeyAChevron, false);
            SetChevron(AirKeyDChevron, false);
            SetBarProgress(AirBarFillCol, AirBarRestCol, 0);
            AirBarFill.Background = AirFillBrush("idle", false, "idle");
            _lastAirAccelCount = -1;
            AirAccelText.Text = string.Empty;
            AirAccelText.Visibility = Visibility.Collapsed;
            AirMetaText.Text = $"{L("切键延迟", "Switch delay")} —  ·  {L("平均", "avg")} —";
        }

        private void ResetExtendedVisuals()
        {
            RecoilChart.Children.Clear();
            _lastRecoilRevision = ulong.MaxValue;
            _lastRecoilCountsPerPixel = double.NaN;
            _lastRecoilStrokeWidth = double.NaN;
            _lastRecoilStrokeColor = null;
            _lastAirSyncRevision = ulong.MaxValue;
            RecoilHeader.Visibility = Visibility.Visible;
            RecoilMetaText.Text = L("等待开火", "Waiting for fire");
            ResetAirSyncVisuals();
        }

        private void ApplyExtendedLocale()
        {
            AirMetaText.Text = $"{L("切键延迟", "Switch delay")} —  ·  {L("平均", "avg")} —";
        }

        private sealed class WidgetModulePlacement
        {
            public WidgetModulePlacement()
            {
            }

            public WidgetModulePlacement(string id, double x, double y, double width, double height, int zIndex)
            {
                Id = id;
                Visible = true;
                X = x;
                Y = y;
                Width = width;
                Height = height;
                Opacity = 1;
                ZIndex = zIndex;
            }

            public string Id { get; set; }
            public bool Visible { get; set; }
            public double X { get; set; }
            public double Y { get; set; }
            public double Width { get; set; }
            public double Height { get; set; }
            public double Opacity { get; set; }
            public int ZIndex { get; set; }
        }

        private struct RawTracePoint
        {
            public RawTracePoint(double x, double y)
            {
                X = x;
                Y = y;
            }

            public double X { get; }
            public double Y { get; }
        }
    }
}
