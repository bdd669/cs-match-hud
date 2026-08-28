using System;
using Microsoft.Gaming.XboxGameBar;
using Windows.ApplicationModel.Activation;
using Windows.UI.Xaml;
using Windows.UI.Xaml.Controls;
using Windows.UI.Xaml.Navigation;

namespace CSMatchHudWidget
{
    sealed partial class App : Application
    {
        private XboxGameBarWidget _widget;

        public App()
        {
            InitializeComponent();
            Suspending += OnSuspending;
        }

        protected override void OnActivated(IActivatedEventArgs args)
        {
            if (args.Kind != ActivationKind.Protocol)
            {
                return;
            }

            var protocolArgs = args as IProtocolActivatedEventArgs;
            if (protocolArgs?.Uri?.Scheme != "ms-gamebarwidget")
            {
                return;
            }

            var widgetArgs = args as XboxGameBarWidgetActivatedEventArgs;
            if (widgetArgs == null)
            {
                return;
            }

            if (!widgetArgs.IsLaunchActivation)
            {
                return;
            }

            if (widgetArgs.AppExtensionId != "CSMatchHudWidget")
            {
                return;
            }

            var rootFrame = new Frame();
            rootFrame.NavigationFailed += OnNavigationFailed;
            Window.Current.Content = rootFrame;
            try
            {
                _widget = new XboxGameBarWidget(widgetArgs, Window.Current.CoreWindow, rootFrame);
                if (!rootFrame.Navigate(typeof(WidgetPage), _widget))
                {
                    ShowDiagnostic(rootFrame, "CS Match HUD Widget could not open its display. Reopen it from Game Bar.");
                }
                Window.Current.Closed += OnWidgetWindowClosed;
                Window.Current.Activate();
            }
            catch (Exception ex)
            {
                System.Diagnostics.Debug.WriteLine($"[CSMatchHudWidget] activation failed: {ex}");
                ShowDiagnostic(rootFrame, "CS Match HUD Widget could not start. Reopen it from Game Bar.");
                Window.Current.Activate();
            }
        }

        private void OnWidgetWindowClosed(object sender, Windows.UI.Core.CoreWindowEventArgs e)
        {
            _widget = null;
            Window.Current.Closed -= OnWidgetWindowClosed;
        }

        private void OnNavigationFailed(object sender, NavigationFailedEventArgs e)
        {
            e.Handled = true;
            var frame = sender as Frame;
            if (frame != null)
            {
                ShowDiagnostic(frame, "CS Match HUD Widget could not load. Reopen it from Game Bar.");
            }
        }

        private static void ShowDiagnostic(Frame frame, string message)
        {
            frame.Content = new Grid
            {
                Background = new Windows.UI.Xaml.Media.SolidColorBrush(
                    Windows.UI.Color.FromArgb(0xCC, 0x0F, 0x17, 0x2A)),
                Children =
                {
                    new TextBlock
                    {
                        Text = message,
                        Foreground = new Windows.UI.Xaml.Media.SolidColorBrush(Windows.UI.Colors.White),
                        TextWrapping = TextWrapping.Wrap,
                        HorizontalAlignment = HorizontalAlignment.Center,
                        VerticalAlignment = VerticalAlignment.Center,
                        Margin = new Thickness(24),
                    },
                },
            };
        }

        private void OnSuspending(object sender, Windows.ApplicationModel.SuspendingEventArgs e)
        {
            var deferral = e.SuspendingOperation.GetDeferral();
            _widget = null;
            deferral.Complete();
        }
    }
}
