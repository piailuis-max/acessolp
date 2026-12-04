import 'dart:async';
import 'dart:typed_data';
import 'package:flutter/material.dart';
import '../bridge/acessolp_bridge.dart';
import 'file_manager_drawer.dart';

class RemoteSessionScreen extends StatefulWidget {
  final ComputerItem computer;
  const RemoteSessionScreen({super.key, required this.computer});

  @override
  State<RemoteSessionScreen> createState() => _RemoteSessionScreenState();
}

class _RemoteSessionScreenState extends State<RemoteSessionScreen> {
  final GlobalKey<ScaffoldState> _scaffoldKey = GlobalKey<ScaffoldState>();
  Timer? _frameTimer;
  Uint8List? _currentFrame;
  int _frameW = 1280;
  int _frameH = 720;
  Offset? _localCursorPos;
  bool _showTopBar = true;
  bool _viewOnly = false;
  bool _isRecording = false;
  int? _selectedMonitor;

  @override
  void initState() {
    super.initState();
    _frameTimer = Timer.periodic(const Duration(milliseconds: 66), (_) {
      final frame = AcessoLpBridge.instance.pollFrame();
      if (frame != null && mounted) {
        // Lê largura e altura direto do cabeçalho BMP (offsets 18 e 22, little-endian)
        if (frame.length >= 26) {
          final bd = ByteData.sublistView(frame, 0, 26);
          final w = bd.getInt32(18, Endian.little);
          final h = bd.getInt32(22, Endian.little).abs();
          if (w > 0 && h > 0) {
            _frameW = w;
            _frameH = h;
          }
        }
        setState(() {
          _currentFrame = frame;
        });
      }
    });
  }

  @override
  void dispose() {
    _frameTimer?.cancel();
    super.dispose();
  }

  void _notify(String text) {
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text(text), duration: const Duration(seconds: 2)),
    );
  }

  /// Converte o toque na tela considerando as tarjas pretas do BoxFit.contain
  void _handlePointer(Offset localPos, Size boxSize, {bool? leftClick}) {
    setState(() {
      _localCursorPos = localPos;
    });
    if (_viewOnly || boxSize.width <= 0 || boxSize.height <= 0) return;

    final imgAspect = _frameW / _frameH;
    final boxAspect = boxSize.width / boxSize.height;

    double renderW, renderH, offsetX, offsetY;
    if (boxAspect > imgAspect) {
      renderH = boxSize.height;
      renderW = renderH * imgAspect;
      offsetX = (boxSize.width - renderW) / 2.0;
      offsetY = 0.0;
    } else {
      renderW = boxSize.width;
      renderH = renderW / imgAspect;
      offsetX = 0.0;
      offsetY = (boxSize.height - renderH) / 2.0;
    }

    final relX = ((localPos.dx - offsetX) / renderW).clamp(0.0, 1.0);
    final relY = ((localPos.dy - offsetY) / renderH).clamp(0.0, 1.0);

    final normX = (relX * 65535).round();
    final normY = (relY * 65535).round();
    AcessoLpBridge.instance.sendMouseMove(normX, normY, leftClick: leftClick);
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      key: _scaffoldKey,
      endDrawer: const FileManagerDrawer(),
      body: Stack(
        children: [
          LayoutBuilder(
            builder: (context, constraints) {
              final viewSize = Size(constraints.maxWidth, constraints.maxHeight);
              return GestureDetector(
                onTapDown: (d) {
                  _handlePointer(d.localPosition, viewSize, leftClick: true);
                  _handlePointer(d.localPosition, viewSize, leftClick: false);
                },
                onPanStart: (d) {
                  _handlePointer(d.localPosition, viewSize);
                },
                onPanUpdate: (d) {
                  _handlePointer(d.localPosition, viewSize);
                },
                child: Container(
                  color: Colors.black,
                  width: double.infinity,
                  height: double.infinity,
                  child: _currentFrame != null
                      ? Image.memory(
                          _currentFrame!,
                          fit: BoxFit.contain,
                          gaplessPlayback: true,
                        )
                      : Center(
                          child: Column(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              const CircularProgressIndicator(color: Color(0xFF00B4D8)),
                              const SizedBox(height: 16),
                              Text(
                                'Conectado a ${widget.computer.hostname}',
                                style: const TextStyle(fontSize: 18, fontWeight: FontWeight.bold),
                              ),
                              const SizedBox(height: 6),
                              Text(
                                _viewOnly
                                    ? 'Modo Apenas Visualizar Ativo'
                                    : 'Aguardando primeiro frame de vídeo do host...',
                                style: const TextStyle(color: Colors.grey),
                              ),
                            ],
                          ),
                        ),
                ),
              );
            },
          ),

          // Indicador visual do ponteiro no Android/tela de toque
          if (_localCursorPos != null && _currentFrame != null)
            Positioned(
              left: _localCursorPos!.dx - 6,
              top: _localCursorPos!.dy - 6,
              child: IgnorePointer(
                child: Container(
                  width: 14,
                  height: 14,
                  decoration: BoxDecoration(
                    color: const Color(0xFF00B4D8).withOpacity(0.5),
                    shape: BoxShape.circle,
                    border: Border.all(color: Colors.white, width: 1.5),
                  ),
                ),
              ),
            ),

          Positioned(
            top: 0,
            left: 0,
            right: 0,
            height: 24,
            child: MouseRegion(
              onEnter: (_) => setState(() => _showTopBar = true),
              child: GestureDetector(
                onVerticalDragDown: (_) => setState(() => _showTopBar = true),
                child: Container(color: Colors.transparent),
              ),
            ),
          ),

          if (_showTopBar)
            Positioned(
              top: 12,
              left: 0,
              right: 0,
              child: Center(
                child: MouseRegion(
                  onExit: (_) => setState(() => _showTopBar = false),
                  child: Container(
                    padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                    decoration: BoxDecoration(
                      color: const Color(0xFF161B26).withOpacity(0.92),
                      borderRadius: BorderRadius.circular(24),
                      border: Border.all(color: Colors.white24),
                    ),
                    child: SingleChildScrollView(
                      scrollDirection: Axis.horizontal,
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          IconButton(
                            tooltip: 'Enviar Ctrl+Alt+Del',
                            icon: const Icon(Icons.security, size: 20),
                            onPressed: () {
                              AcessoLpBridge.instance.sendCtrlAltDel();
                              _notify('Ctrl+Alt+Del enviado para o Windows remoto');
                            },
                          ),
                          PopupMenuButton<int?>(
                            tooltip: 'Selecionar Monitor',
                            icon: const Icon(Icons.monitor, size: 20),
                            onSelected: (val) {
                              setState(() => _selectedMonitor = val);
                              AcessoLpBridge.instance.selectMonitor(val);
                            },
                            itemBuilder: (_) => const [
                              PopupMenuItem(value: null, child: Text('Todos os Monitores')),
                              PopupMenuItem(value: 0, child: Text('Monitor 1')),
                              PopupMenuItem(value: 1, child: Text('Monitor 2')),
                            ],
                          ),
                          IconButton(
                            tooltip: _viewOnly ? 'Ativar Controle' : 'Apenas Visualizar',
                            icon: Icon(
                              _viewOnly ? Icons.visibility : Icons.mouse,
                              color: _viewOnly ? Colors.amber : Colors.white,
                              size: 20,
                            ),
                            onPressed: () {
                              setState(() => _viewOnly = !_viewOnly);
                              AcessoLpBridge.instance.setViewOnly(_viewOnly);
                            },
                          ),
                          IconButton(
                            tooltip: 'Tirar Foto da Tela',
                            icon: const Icon(Icons.camera_alt, size: 20),
                            onPressed: () async {
                              final file = await AcessoLpBridge.instance.takeScreenshot();
                              _notify('Foto salva: $file');
                            },
                          ),
                          IconButton(
                            tooltip: _isRecording ? 'Parar Gravação' : 'Gravar Sessão',
                            icon: Icon(
                              Icons.fiber_manual_record,
                              color: _isRecording ? Colors.redAccent : Colors.white,
                              size: 20,
                            ),
                            onPressed: () {
                              setState(() => _isRecording = !_isRecording);
                              _notify(_isRecording ? 'Gravação iniciada' : 'Vídeo salvo na pasta por data');
                            },
                          ),
                          IconButton(
                            tooltip: 'Gerenciador de Arquivos',
                            icon: const Icon(Icons.folder_open, size: 20),
                            onPressed: () => _scaffoldKey.currentState?.openEndDrawer(),
                          ),
                          const VerticalDivider(),
                          IconButton(
                            tooltip: 'Encerrar Sessão',
                            icon: const Icon(Icons.call_end, color: Colors.redAccent, size: 20),
                            onPressed: () => Navigator.pop(context),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}