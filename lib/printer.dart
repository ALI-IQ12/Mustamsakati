part of 'main.dart';

// Vector rendering keeps even the smallest header and palette swatches
// independent of asset-bundle loading and GPU texture downsampling.
const printerColors = {
  'graphite': [0xff424650, 0xff232730, 0xff11141a],
  'blue': [0xff279aff, 0xff1255ea, 0xff001c94],
  'violet': [0xffa775ff, 0xff6733d6, 0xff351078],
  'jade': [0xff25c8ad, 0xff00857a, 0xff004335],
  'coral': [0xffff8266, 0xffd53b41, 0xff82102d],
  'amber': [0xffffb43f, 0xffee710b, 0xff983503],
  'rose': [0xfff786c8, 0xffc4267b, 0xff700536],
  'cyan': [0xff43d5ea, 0xff038db3, 0xff003f64],
};
Widget logo(String name, double size) => SizedBox.square(
  dimension: size,
  child: CustomPaint(key: ValueKey('printer-$name'), painter: _Printer(name)),
);

class _Printer extends CustomPainter {
  final String tint;
  const _Printer(this.tint);
  @override
  bool shouldRepaint(_Printer old) => old.tint != tint;
  @override
  void paint(Canvas c, Size size) {
    c.save();
    c.scale(size.width / 528);
    Paint gradient(Rect r, List<int> shades, {bool horizontal = false}) =>
        Paint()
          ..shader = LinearGradient(
            begin: horizontal ? Alignment.centerLeft : Alignment.topCenter,
            end: horizontal ? Alignment.centerRight : Alignment.bottomCenter,
            colors: shades.map(Color.new).toList(),
          ).createShader(r);
    RRect rounded(Rect r, double radius) =>
        RRect.fromRectAndRadius(r, Radius.circular(radius));
    const tile = Rect.fromLTWH(0, 0, 528, 528);
    c.drawRRect(
      rounded(tile, 121),
      gradient(tile, printerColors[tint] ?? printerColors['graphite']!),
    );
    final shadow = Paint()
      ..color = const Color(0x66050817)
      ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 13);
    c.drawRRect(rounded(const Rect.fromLTWH(65, 230, 398, 179), 38), shadow);
    final top = Path()
      ..moveTo(64, 248)
      ..quadraticBezierTo(65, 232, 78, 210)
      ..lineTo(95, 186)
      ..quadraticBezierTo(103, 171, 123, 171)
      ..lineTo(406, 171)
      ..quadraticBezierTo(424, 171, 433, 186)
      ..lineTo(453, 216)
      ..quadraticBezierTo(464, 235, 464, 248)
      ..close();
    c.drawPath(
      top,
      gradient(top.getBounds(), [0xffc0c5d6, 0xfff9fbff, 0xffb9c0d4]),
    );
    c.drawRRect(
      rounded(const Rect.fromLTWH(129, 175, 270, 19), 8),
      Paint()..color = const Color(0xff525566),
    );
    const paper = Rect.fromLTWH(144, 77, 240, 117);
    c.drawRRect(
      rounded(paper, 9),
      gradient(paper, [0xfff6f8ff, 0xffffffff, 0xfffbfcff, 0xffd4d8e9]),
    );
    const box = Rect.fromLTWH(64, 204, 400, 195);
    c.drawRRect(
      rounded(box, 36),
      gradient(box, [
        0xfff7faff,
        0xffd7daea,
        0xffc0c5db,
        0xffb4b8cd,
        0xff7d8198,
      ]),
    );
    c.drawRRect(
      rounded(box, 36),
      gradient(box, [
        0x660e152e,
        0x44ffffff,
        0x00ffffff,
        0x26ffffff,
        0x00ffffff,
        0x44ffffff,
        0x660e152e,
      ], horizontal: true),
    );
    c.drawRRect(
      rounded(box, 36),
      Paint()
        ..color = const Color(0x8dffffff)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2,
    );
    const slot = Rect.fromLTWH(120, 295, 288, 104);
    c.drawRRect(
      rounded(slot, 24),
      gradient(slot, [0xff0b0c12, 0xff14141b, 0xff373742]),
    );
    c.drawCircle(
      const Offset(415, 258),
      16,
      Paint()
        ..color = const Color(0x99ff9d00)
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 8),
    );
    c.drawCircle(
      const Offset(415, 258),
      12,
      Paint()
        ..shader = const RadialGradient(
          colors: [Color(0xffffffdf), Color(0xffffdc43), Color(0xffff8700)],
        ).createShader(const Rect.fromLTWH(403, 246, 24, 24)),
    );
    final card = Path()
      ..moveTo(161, 344)
      ..lineTo(367, 344)
      ..quadraticBezierTo(375, 344, 378, 353)
      ..lineTo(402, 444)
      ..quadraticBezierTo(405, 464, 382, 464)
      ..lineTo(146, 464)
      ..quadraticBezierTo(123, 464, 126, 444)
      ..lineTo(150, 353)
      ..quadraticBezierTo(153, 344, 161, 344)
      ..close();
    c.drawPath(card.shift(const Offset(0, 8)), shadow);
    c.drawPath(
      card,
      gradient(card.getBounds(), [
        0xffad741b,
        0xffffc541,
        0xffffdf83,
        0xffffe493,
        0xffffd357,
        0xffffbd21,
      ]),
    );
    c.drawPath(
      card,
      Paint()
        ..color = const Color(0xffffdc74)
        ..strokeWidth = 2
        ..style = PaintingStyle.stroke,
    );
    final ink = Paint()..color = const Color(0xff49321a);
    c.drawOval(const Rect.fromLTWH(181, 370, 40, 34), ink);
    c.drawPath(
      Path()
        ..moveTo(164, 430)
        ..quadraticBezierTo(171, 404, 201, 405)
        ..quadraticBezierTo(231, 405, 237, 430)
        ..quadraticBezierTo(238, 435, 231, 435)
        ..lineTo(170, 435)
        ..quadraticBezierTo(163, 435, 164, 430)
        ..close(),
      ink,
    );
    c.drawRRect(rounded(const Rect.fromLTWH(256, 377, 90, 12), 6), ink);
    c.drawRRect(rounded(const Rect.fromLTWH(256, 405, 93, 12), 6), ink);
    c.restore();
  }
}
