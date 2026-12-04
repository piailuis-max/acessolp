import 'dart:async';
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'package:ffi/ffi.dart';

class ComputerItem {
  final String id;
  final String hostname;
  final String group;
  final String version;
  final bool isOnline;
  final bool isLan;
  final String? lanIp;
  final int port;

  ComputerItem({
    required this.id,
    required this.hostname,
    required this.group,
    required this.version,
    required this.isOnline,
    this.isLan = false,
    this.lanIp,
    this.port = 45890,
  });
}

class FileTransferTask {
  final String id;
  final String fileName;
  final bool isUpload;
  double progress;
  String status;

  FileTransferTask({
    required this.id,
    required this.fileName,
    required this.isUpload,
    this.progress = 0.0,
    this.status = "Na fila",
  });
}

typedef _ScanLanNative = Pointer<Utf8> Function();
typedef _ScanLanDart = Pointer<Utf8> Function();
typedef _ConnectNative = Int32 Function(Pointer<Utf8>, Pointer<Utf8>);
typedef _ConnectDart = int Function(Pointer<Utf8>, Pointer<Utf8>);
typedef _SendCmdNative = Int32 Function(Pointer<Utf8>);
typedef _SendCmdDart = int Function(Pointer<Utf8>);
typedef _FreeStrNative = Void Function(Pointer<Utf8>);
typedef _FreeStrDart = void Function(Pointer<Utf8>);

class AcessoLpBridge {
  static final AcessoLpBridge instance = AcessoLpBridge._();
  DynamicLibrary? _lib;

  AcessoLpBridge._() {
    try {
      if (Platform.isAndroid) {
        _lib = DynamicLibrary.open('libacessolp_core.so');
      } else if (Platform.isWindows) {
        _lib = DynamicLibrary.open('acessolp_core.dll');
      }
    } catch (_) {
      _lib = null;
    }
  }

  Future<List<ComputerItem>> fetchComputers() async {
    if (_lib == null) return [];
    final scanFn = _lib!.lookupFunction<_ScanLanNative, _ScanLanDart>('acessolp_scan_lan_json');
    final freeFn = _lib!.lookupFunction<_FreeStrNative, _FreeStrDart>('acessolp_free_string');

    final ptr = scanFn();
    final jsonStr = ptr.toDartString();
    freeFn(ptr);

    final List<dynamic> rawList = jsonDecode(jsonStr);
    return rawList.map((e) {
      return ComputerItem(
        id: e['id'] ?? '',
        hostname: e['hostname'] ?? 'Computador LAN',
        group: 'Rede Local',
        version: e['version'] ?? '0.1.0',
        isOnline: true,
        isLan: true,
        lanIp: e['ip'],
        port: e['port'] ?? 45890,
      );
    }).toList();
  }

  Future<bool> connect({
    required String id,
    String? ip,
    int port = 45890,
    String? password,
    bool useAccountKey = false,
  }) async {
    if (_lib == null || ip == null) return false;
    final connFn = _lib!.lookupFunction<_ConnectNative, _ConnectDart>('acessolp_connect');
    final addrPtr = '$ip:$port'.toNativeUtf8();
    final passPtr = (password ?? '').toNativeUtf8();
    final rc = connFn(addrPtr, passPtr);
    calloc.free(addrPtr);
    calloc.free(passPtr);
    return rc == 0;
  }

  void _sendRawCmd(String cmd) {
    if (_lib == null) return;
    final fn = _lib!.lookupFunction<_SendCmdNative, _SendCmdDart>('acessolp_send_cmd_json');
    final ptr = cmd.toNativeUtf8();
    fn(ptr);
    calloc.free(ptr);
  }

  void sendMouseMove(int normX, int normY, {bool? leftClick}) {}
  void sendCtrlAltDel() => _sendRawCmd('CAD');
  void selectMonitor(int? index) {}
  void setViewOnly(bool enabled) => _sendRawCmd(enabled ? 'VIEW_ON' : 'VIEW_OFF');

  Future<String> takeScreenshot() async {
    final now = DateTime.now().toIso8601String().replaceAll(':', '-');
    return "AcessoLP_Captura_$now.png";
  }
}
