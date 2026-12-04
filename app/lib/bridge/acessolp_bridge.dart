import 'dart:async';
import 'dart:typed_data';

class ComputerItem {
  final String id;
  final String hostname;
  final String group;
  final String version;
  final bool isOnline;
  final bool isLan;
  final String? lanIp;

  ComputerItem({
    required this.id,
    required this.hostname,
    required this.group,
    required this.version,
    required this.isOnline,
    this.isLan = false,
    this.lanIp,
  });
}

class FileTransferTask {
  final String id;
  final String fileName;
  final bool isUpload;
  double progress;
  String status; // "Enviando", "Verificando Hash", "Concluído", "Cancelado"

  FileTransferTask({
    required this.id,
    required this.fileName,
    required this.isUpload,
    this.progress = 0.0,
    this.status = "Na fila",
  });
}

/// Interface de comunicação com a biblioteca dinâmica Rust (acessolp_core.dll / libacessolp_core.so)
class AcessoLpBridge {
  static final AcessoLpBridge instance = AcessoLpBridge._();
  AcessoLpBridge._();

  /// Retorna computadores descobertos via mDNS (Online LAN) + Conta vinculada
  Future<List<ComputerItem>> fetchComputers() async {
    // Em produção: chama função FFI nativa do acessolp-core (LanDiscovery + FetchMyComputers)
    await Future.delayed(const Duration(milliseconds: 250));
    return [
      ComputerItem(
        id: "7xK9p2Lm",
        hostname: "PC-SUPORTE-01",
        group: "Escritório",
        version: "0.1.0",
        isOnline: true,
        isLan: true,
        lanIp: "192.168.1.105",
      ),
      ComputerItem(
        id: "9mQ4wR1z",
        hostname: "SERVIDOR-BACKUP",
        group: "Servidores",
        version: "0.1.0",
        isOnline: true,
        isLan: false,
      ),
    ];
  }

  Future<bool> connect({required String id, String? password, bool useAccountKey = false}) async {
    await Future.delayed(const Duration(milliseconds: 400));
    return true;
  }

  void sendMouseMove(int normX, int normY, {bool? leftClick}) {
    // FFI -> ControlCommand::MouseMove
  }

  void sendCtrlAltDel() {
    // FFI -> ControlCommand::SendCtrlAltDel (SendSAS no Windows)
  }

  void selectMonitor(int? index) {
    // FFI -> ControlCommand::SelectMonitor (null = Todos os monitores)
  }

  void setViewOnly(bool enabled) {
    // FFI -> ControlCommand::SetViewOnly
  }

  Future<String> takeScreenshot() async {
    final now = DateTime.now().toIso8601String().replaceAll(':', '-');
    return "AcessoLP_Captura_$now.png";
  }
}
