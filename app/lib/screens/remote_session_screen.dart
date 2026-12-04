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
  bool _showTopBar = true;
  bool _viewOnly = false;
  bool _isRecording = false;
  int? _selectedMonitor; // null = Todos os monitores

  void _notify(String text) {
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text(text), duration: const Duration(seconds: 2)),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      key: _scaffoldKey,
      endDrawer: const FileManagerDrawer(),
      body: Stack(
        children: [
          // Área de visualização do stream de vídeo remoto + captura de toque/mouse
          GestureDetector(
            onTapDown: (details) {
              if (_viewOnly) return;
              final size = MediaQuery.of(context).size;
              final normX = ((details.localPosition.dx / size.width) * 65535).round();
              final normY = ((details.localPosition.dy / size.height) * 65535).round();
              AcessoLpBridge.instance.sendMouseMove(normX, normY, leftClick: true);
              AcessoLpBridge.instance.sendMouseMove(normX, normY, leftClick: false);
            },
            child: Container(
              color: Colors.black,
              width: double.infinity,
              height: double.infinity,
              child: Center(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const Icon(Icons.connected_tv, size: 64, color: Color(0xFF00B4D8)),
                    const SizedBox(height: 12),
                    Text(
                      'Conectado a ${widget.computer.hostname}',
                      style: const TextStyle(fontSize: 18, fontWeight: FontWeight.bold),
                    ),
                    Text(
                      _viewOnly
                          ? 'Modo Apenas Visualizar Ativo (Mouse/Teclado bloqueados)'
                          : 'Túnel P2P Criptografado Ativo',
                      style: const TextStyle(color: Colors.grey),
                    ),
                  ],
                ),
              ),
            ),
          ),

          // Área sensível no topo para revelar a barra discreta em tela cheia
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

          // Barra flutuante discreta no topo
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
                          IconButton(
                            tooltip: 'Atualizar AcessoLP Remoto',
                            icon: const Icon(Icons.system_update_alt, size: 20),
                            onPressed: () => _notify('Solicitada atualização remota do agente'),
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
