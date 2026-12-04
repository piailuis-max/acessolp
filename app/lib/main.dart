import 'package:flutter/material.dart';
import 'screens/computers_screen.dart';

void main() {
  runApp(const AcessoLpApp());
}

class AcessoLpApp extends StatelessWidget {
  const AcessoLpApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'AcessoLP',
      debugShowCheckedModeBanner: false,
      theme: ThemeData.dark().copyWith(
        colorScheme: const ColorScheme.dark(
          primary: Color(0xFF00B4D8),
          secondary: Color(0xFF48CAE4),
          surface: Color(0xFF12161F),
        ),
        scaffoldBackgroundColor: const Color(0xFF0B0E14),
        cardColor: const Color(0xFF161B26),
      ),
      home: const ComputersScreen(),
    );
  }
}
