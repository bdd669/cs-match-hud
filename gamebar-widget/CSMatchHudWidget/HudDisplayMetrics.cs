using System;
using Windows.UI;
using Windows.UI.Xaml.Media;

namespace CSMatchHudWidget
{
    internal static class HudDisplayMetrics
    {
        public const double StatTextScaleMin = 0.6;
        public const double StatTextScaleMax = 1.6;
        public const double LineStrokeWidthMin = 0.5;
        public const double LineStrokeWidthMax = 4.0;
        public const double ChartOpacityMin = 0.15;
        public const double ChartOpacityMax = 1.0;
        public const double LabelMinPx = 7;
        public const double LabelMaxPx = 14;
        public const double ValueMinPx = 8;
        public const double ValueMaxPx = 16;
        public const double LabelBasePx = 9;
        public const double ValueBasePx = 10;
        public const double PanelReferenceHeight = 110.0;
        public const double HeightFactorMin = 0.85;
        public const double HeightFactorMax = 1.15;

        public readonly struct PanelLayoutMetrics
        {
            public PanelLayoutMetrics(double heightFactor, double chartPadY, double statsMarginBottom)
            {
                HeightFactor = heightFactor;
                ChartPadY = chartPadY;
                StatsMarginBottom = statsMarginBottom;
            }

            public double HeightFactor { get; }
            public double ChartPadY { get; }
            public double StatsMarginBottom { get; }
        }

        public static double ClampStatTextScale(double value)
        {
            return Math.Max(StatTextScaleMin, Math.Min(StatTextScaleMax, value));
        }

        public static PanelLayoutMetrics ComputePanelLayout(double panelHeight)
        {
            var height = Math.Max(0, panelHeight);
            var factor = height <= 0
                ? 1.0
                : Math.Max(HeightFactorMin, Math.Min(HeightFactorMax, height / PanelReferenceHeight));
            double padY;
            if (height < 80)
            {
                padY = 2;
            }
            else if (height < 130)
            {
                padY = 3;
            }
            else
            {
                padY = 4;
            }

            return new PanelLayoutMetrics(factor, padY, 2);
        }

        public static double ClampLineStrokeWidth(double value)
        {
            return Math.Max(LineStrokeWidthMin, Math.Min(LineStrokeWidthMax, value));
        }

        public static double ClampChartOpacity(double value)
        {
            return Math.Max(ChartOpacityMin, Math.Min(ChartOpacityMax, value));
        }

        public static Brush BrushFromBackgroundColor(string value)
        {
            Color color;
            if (!TryParseBackgroundColor(value, out color) || color.A == 0)
            {
                return new SolidColorBrush(Colors.Transparent);
            }

            return new SolidColorBrush(color);
        }

        public static bool TryParseBackgroundColor(string value, out Color color)
        {
            color = Colors.Transparent;
            if (string.IsNullOrWhiteSpace(value))
            {
                return false;
            }

            var hex = value.Trim();
            if (hex.StartsWith("#", StringComparison.Ordinal))
            {
                hex = hex.Substring(1);
            }

            if (hex.Length == 3 || hex.Length == 4 || hex.Length == 6 || hex.Length == 8)
            {
                foreach (var ch in hex)
                {
                    if (!IsHexDigit(ch))
                    {
                        return false;
                    }
                }
            }
            else
            {
                return false;
            }

            try
            {
                if (hex.Length == 3)
                {
                    color = Color.FromArgb(
                        255,
                        Convert.ToByte(new string(hex[0], 2), 16),
                        Convert.ToByte(new string(hex[1], 2), 16),
                        Convert.ToByte(new string(hex[2], 2), 16));
                    return true;
                }

                if (hex.Length == 4)
                {
                    color = Color.FromArgb(
                        Convert.ToByte(new string(hex[3], 2), 16),
                        Convert.ToByte(new string(hex[0], 2), 16),
                        Convert.ToByte(new string(hex[1], 2), 16),
                        Convert.ToByte(new string(hex[2], 2), 16));
                    return true;
                }

                if (hex.Length == 6)
                {
                    color = Color.FromArgb(
                        255,
                        Convert.ToByte(hex.Substring(0, 2), 16),
                        Convert.ToByte(hex.Substring(2, 2), 16),
                        Convert.ToByte(hex.Substring(4, 2), 16));
                    return true;
                }

                color = Color.FromArgb(
                    Convert.ToByte(hex.Substring(6, 2), 16),
                    Convert.ToByte(hex.Substring(0, 2), 16),
                    Convert.ToByte(hex.Substring(2, 2), 16),
                    Convert.ToByte(hex.Substring(4, 2), 16));
                return true;
            }
            catch
            {
                color = Colors.Transparent;
                return false;
            }
        }

        private static bool IsHexDigit(char ch)
        {
            return (ch >= '0' && ch <= '9')
                || (ch >= 'a' && ch <= 'f')
                || (ch >= 'A' && ch <= 'F');
        }

        public static (double LabelPx, double ValuePx) ComputeStatFontSizes(double userScale)
        {
            return ComputeStatFontSizes(userScale, 1.0);
        }

        public static (double LabelPx, double ValuePx) ComputeStatFontSizes(double userScale, double heightFactor)
        {
            var factor = Math.Max(HeightFactorMin, Math.Min(HeightFactorMax, heightFactor));
            var scale = ClampStatTextScale(userScale * factor);
            var labelPx = Math.Max(LabelMinPx, Math.Min(LabelMaxPx, Math.Round(LabelBasePx * scale)));
            var valuePx = Math.Max(ValueMinPx, Math.Min(ValueMaxPx, Math.Round(ValueBasePx * scale)));
            return (labelPx, valuePx);
        }
    }
}
