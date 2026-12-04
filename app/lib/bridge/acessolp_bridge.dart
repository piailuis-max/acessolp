import 'dart:async';
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:typed_data';
import 'package:ffi/ffi.dart';

class HostSessionInfo {
  final String id;
  final String tempPassword;
  final bool easyEnabled;
  final String easyPassword;
  final int port;

  HostSessionInfo({
    required this.id,
    required this.tempPassword,
    this.easyEnabled = false,
    this.easyPassword = '',
    required this.port,
  });
}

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

typedef _StartHostNative = Pointer<Utf8> Function(Pointer<Utf8>, Pointer<Utf8>);
typedef _StartHostDart = Pointer<Utf8> Function(Pointer<Utf8>, Pointer<Utf8>);
typedef _UpdatePassNative = Pointer<Utf8> Function(Pointer<Utf8>, Int32, Int32);
typedef _UpdatePassDart = Pointer<Utf8> Function(Pointer<Utf8>, int, int);
typedef _ScanLanNative = Pointer<Utf8> Function();
typedef _ScanLanDart = Pointer<Utf8> Function();
typedef _ConnectNative = Int32 Function(Pointer<Utf8>, Pointer<Utf8>);
typedef _ConnectDart = int Function(Pointer<Utf8>, Pointer<Utf8>);
typedef _PollFrameNative = Int32 Function(Pointer<Uint8>, Int32);
typedef _PollFrameDart = int Function(Pointer<Uint8>, int);
typedef _SendCmdNative = Int32 Function(Pointer<Utf8>);
typedef _SendCmdDart = int Function(Pointer<Utf8>);
typedef _LastErrorNative = Pointer<Utf8> Function();
typedef _LastErrorDart = Pointer<Utf8> Function();
typedef _FreeStrNative = Void Function(Pointer<Utf8>);
typedef _FreeStrDart = void Function(Pointer<Utf8>);

class AcessoLpBridge {
  static final AcessoLpBridge instance = AcessoLpBridge._();
  DynamicLibrary? _lib;
  Pointer<Uint8>? _frameBuffer;
  static const int _maxFrameBytes = 12 * 1024 * 1024; // 12 MB buffer BMP

  AcessoLpBridge._() {
    try {
      if (Platform.isAndroid) {
        _lib = DynamicLibrary.open('libacessolp_core.so');
      } else if (Platform.isWindows) {
        _lib = DynamicLibrary.open('acessolp_core.dll');
      }
      if (_lib != null) {
        _frameBuffer = calloc<Uint8>(_maxFrameBytes);
      }
    } catch (_) {
      _lib = null;
    }
  }

  String _resolveStorageDir() {
    if (Platform.isAndroid) {
      return '/data/user/0/com.example.acessolp_app/files';
    }
    final appData = Platform.environment['APPDATA'];
    if (appData != null && appData.isNotEmpty) {
      return '$appData\\AcessoLP';
    }
    return Directory.systemTemp.path;
  }

  String getLastError() {
    if (_lib == null) return 'Biblioteca nativa não carregada';
    final errFn = _lib!.lookupFunction<_LastErrorNative, _LastErrorDart>('acessolp_last_error');
    final freeFn = _lib!.lookupFunction<_FreeStrNative, _FreeStrDart>('acessolp_free_string');
    final p = errFn();
    final msg = p.toDartString();
    freeFn(p);
    return msg;
  }

  HostSessionInfo startHost(String hostname) {
    if (_lib == null) {
      return HostSessionInfo(id: 'OFFLINE-00', tempPassword: '------', port: 45890);
    }
    final fn = _lib!.lookupFunction<_StartHostNative, _StartHostDart>('acessolp_start_host_json');
    final freeFn = _lib!.lookupFunction<_FreeStrNative, _FreeStrDart>('acessolp_free_string');
    final hostPtr = hostname.toNativeUtf8();
    final dirPtr = _resolveStorageDir().toNativeUtf8();
    final resPtr = fn(hostPtr, dirPtr);
    final jsonMap = jsonDecode(resPtr.toDartString()) as Map<String, dynamic>;
    calloc.free(hostPtr);
    calloc.free(dirPtr);
    freeFn(resPtr);

    return HostSessionInfo(
      id: jsonMap['id'] ?? '',
      tempPassword: jsonMap['temp_password'] ?? '',
      easyEnabled: jsonMap['easy_enabled'] ?? false,
      easyPassword: jsonMap['easy_password'] ?? '',
      port: jsonMap['port'] ?? 45890,
    );
  }

  String updateHostPasswords({
    required String fixedEasyPassword,
    required bool easyEnabled,
    bool renewTemp = false,
  }) {
    if (_lib == null) return '------';
    final fn = _lib!.lookupFunction<_UpdatePassNative, _UpdatePassDart>('acessolp_update_passwords');
    final freeFn = _lib!.lookupFunction<_FreeStrNative, _FreeStrDart>('acessolp_free_string');
    final fixedPtr = fixedEasyPassword.toNativeUtf8();
    final resPtr = fn(fixedPtr, easyEnabled ? 1 : 0, renewTemp ? 1 : 0);
    final newTemp = resPtr.toDartString();
    calloc.free(fixedPtr);
    freeFn(resPtr);
    return newTemp;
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
    if (_lib == null) return false;
    final connFn = _lib!.lookupFunction<_ConnectNative, _ConnectDart>('acessolp_connect');
    final targetStr = (ip != null && ip.isNotEmpty) ? '$ip:$port' : id;
    final addrPtr = targetStr.toNativeUtf8();
    final passPtr = (password ?? '').toNativeUtf8();
    final rc = connFn(addrPtr, passPtr);
    calloc.free(addrPtr);
    calloc.free(passPtr);
    return rc == 0;
  }

  Uint8List? pollFrame() {
    if (_lib == null || _frameBuffer == null) return null;
    final pollFn = _lib!.lookupFunction<_PollFrameNative, _PollFrameDart>('acessolp_poll_frame');
    final len = pollFn(_frameBuffer!, _maxFrameBytes);
    if (len <= 0) return null;
    return Uint8List.fromList(_frameBuffer!.asTypedList(len));
  }

  void _sendRawCmd(String cmd) {
    if (_lib == null) return;
    final fn = _lib!.lookupFunction<_SendCmdNative, _SendCmdDart>('acessolp_send_cmd_json');
    final ptr = cmd.toNativeUtf8();
    fn(ptr);
    calloc.free(ptr);
  }

  void sendMouseMove(int normX, int normY, {bool? leftClick}) {
    final clickCode = leftClick == null ? '-' : (leftClick ? '1' : '0');
    _sendRawCmd('MOUSE:$normX:$normY:$clickCode');
  }

  void sendCtrlAltDel() => _sendRawCmd('CAD');
  void selectMonitor(int? index) => _sendRawCmd('MON:${index ?? "ALL"}');
  void setViewOnly(bool enabled) => _sendRawCmd(enabled ? 'VIEW_ON' : 'VIEW_OFF');

  Future<String> takeScreenshot() async {
    final now = DateTime.now().toIso8601String().replaceAll(':', '-');
    return "AcessoLP_Captura_$now.png";
  }
}