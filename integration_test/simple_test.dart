import 'package:flutter_test/flutter_test.dart';
import 'package:nerune/main.dart';
import 'package:nerune/src/rust/frb_generated.dart';
import 'package:nerune/services/audio_handler.dart';
import 'package:integration_test/integration_test.dart';
import 'package:audio_service/audio_service.dart';

class MockAudioHandler extends BaseAudioHandler with QueueHandler, SeekHandler {}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  group('Basic App Tests', () {
    testWidgets('App starts and renders main page', (WidgetTester tester) async {
      await tester.pumpWidget(NeruneApp(audioHandler: NeruneAudioHandler()));
      expect(find.byType(NeruneApp), findsOneWidget);
    });

    testWidgets('Can find app title', (WidgetTester tester) async {
      await tester.pumpWidget(NeruneApp(audioHandler: NeruneAudioHandler()));
      expect(find.text('Nerune - Bilibili'), findsOneWidget);
    });
  });
}
