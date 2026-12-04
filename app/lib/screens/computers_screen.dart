import 'dart:io';
import 'package:flutter/material.dart';
import '../bridge/acessolp_bridge.dart';
import 'receive_access_screen.dart';
import 'remote_session_screen.dart';

class ComputersScreen extends StatefulWidget {
  const ComputersScreen({super.key});

  @override
  State<ComputersScreen> createState() => _ComputersScreenState();
}

class _ComputersScreenState extends State<ComputersScreen> {
  final _idController = TextEditingController();
  final _passController = TextEditingController();
  List<ComputerItem> _computers = [];
  bool _loading = true;
  int _selectedMenuIndex = 0;
  late HostSessionInfo _hostInfo;

  @override
  void initState() {
    super.initState();
    _hostInfo = AcessoLpBridge.instance.startHost(Platform.localHostname);
    _loadComputers();
  }

  Future<void> _loadComputers() async {
    setState(() => _loading = true);
    final list = await AcessoLpBridge.instance.fetchComputers();
    setState(() {
      _computers = list;
      _loading = false;
    });
  }

  Future<void> _promptPasswordAndConnect(ComputerItem pc) async {
    if (_passController.text.trim().isNotEmpty) {
      await _openSession(pc, password: _passController.text.trim());
      return;
    }

    final dialogPassController = TextEditingController();
    final typedPass = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text('Conectar a ${pc.hostname}'),
        content: TextField(
          controller: dialogPassController,
          obscureText: true,
          autofocus: true,
          decoration: const InputDecoration(
            labelText: 'Senha de Acesso (Temporária ou Acesso Fácil)',
            border: OutlineInputBorder(),
          ),
          onSubmitted: (val) => Navigator.pop(ctx, val.trim()),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Cancelar'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(ctx, dialogPassController.text.trim()),
            child: const Text('Conectar'),
          ),
        ],
      ),
    );

    if (typedPass != null && typedPass.isNotEmpty) {
      await _openSession(pc, password: typedPass);
    }
  }

  Future<void> _openSession(ComputerItem target, {String? password}) async {
    final ok = await AcessoLpBridge.instance.connect(
      id: target.id,
      ip: target.lanIp,
      port: target.port,
      password: password,
      useAccountKey: password == null,
    );
    if (ok && mounted) {
      Navigator.push(
        context,
        MaterialPageRoute(
          builder: (_) => RemoteSessionScreen(computer: target),
        ),
      );
    } else if (mounted) {
      final detail = AcessoLpBridge.instance.getLastError();
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          duration: const Duration(seconds: 6),
          content: Text(
            detail.isNotEmpty
                ? 'Falha ao conectar: $detail'
                : 'Não foi possível conectar. Verifique o ID/IP e a senha.',
          ),
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final groups = _computers.map((c) => c.group).toSet().toList();

    return Scaffold(
      appBar: AppBar(
        title: Text(
          _selectedMenuIndex == 0 ? 'Conectar Remoto' : 'Receber acesso remoto',
          style: const TextStyle(fontWeight: FontWeight.bold),
        ),
        actions: [
          if (_selectedMenuIndex == 0)
            IconButton(
              tooltip: 'Atualizar rede',
              onPressed: _loadComputers,
              icon: const Icon(Icons.refresh),
            ),
        ],
      ),
      drawer: Drawer(
        child: SafeArea(
          child: Column(
            children: [
              DrawerHeader(
                decoration: const BoxDecoration(color: Color(0xFF12161F)),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisAlignment: MainAxisAlignment.end,
                  children: [
                    const Row(
                      children: [
                        Icon(Icons.shield_outlined, color: Color(0xFF00B4D8), size: 30),
                        SizedBox(width: 10),
                        Text('AcessoLP', style: TextStyle(fontSize: 22, fontWeight: FontWeight.bold)),
                      ],
                    ),
                    const SizedBox(height: 8),
                    Text(
                      'Seu ID: ${_hostInfo.id}',
                      style: const TextStyle(color: Colors.greenAccent, fontSize: 13),
                    ),
                  ],
                ),
              ),
              ListTile(
                leading: const Icon(Icons.cast_connected),
                title: const Text('Conectar Remoto'),
                selected: _selectedMenuIndex == 0,
                selectedTileColor: const Color(0xFF00B4D8).withOpacity(0.15),
                onTap: () {
                  setState(() => _selectedMenuIndex = 0);
                  Navigator.pop(context);
                },
              ),
              ListTile(
                leading: const Icon(Icons.screen_share),
                title: const Text('Receber acesso remoto'),
                selected: _selectedMenuIndex == 1,
                selectedTileColor: const Color(0xFF00B4D8).withOpacity(0.15),
                onTap: () {
                  setState(() => _selectedMenuIndex = 1);
                  Navigator.pop(context);
                },
              ),
            ],
          ),
        ),
      ),
      body: _selectedMenuIndex == 1
          ? ReceiveAccessScreen(hostInfo: _hostInfo)
          : Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Card(
                    child: Padding(
                      padding: const EdgeInsets.all(14),
                      child: Wrap(
                        spacing: 12,
                        runSpacing: 12,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        children: [
                          SizedBox(
                            width: 220,
                            child: TextField(
                              controller: _idController,
                              decoration: const InputDecoration(
                                labelText: 'ID ou IP do Dispositivo',
                                border: OutlineInputBorder(),
                                isDense: true,
                              ),
                            ),
                          ),
                          SizedBox(
                            width: 200,
                            child: TextField(
                              controller: _passController,
                              obscureText: true,
                              decoration: const InputDecoration(
                                labelText: 'Senha de Acesso',
                                border: OutlineInputBorder(),
                                isDense: true,
                              ),
                            ),
                          ),
                          FilledButton.icon(
                            onPressed: () {
                              final targetInput = _idController.text.trim();
                              if (targetInput.isEmpty) return;
                              _openSession(
                                ComputerItem(
                                  id: targetInput,
                                  hostname: 'Acesso ($targetInput)',
                                  group: 'Avulso',
                                  version: '0.1.0',
                                  isOnline: true,
                                  lanIp: targetInput,
                                ),
                                password: _passController.text.trim(),
                              );
                            },
                            icon: const Icon(Icons.login),
                            label: const Text('Conectar'),
                          ),
                        ],
                      ),
                    ),
                  ),
                  const SizedBox(height: 18),
                  const Text(
                    'Meus Computadores',
                    style: TextStyle(fontSize: 18, fontWeight: FontWeight.w600),
                  ),
                  const SizedBox(height: 8),
                  Expanded(
                    child: _loading
                        ? const Center(child: CircularProgressIndicator())
                        : _computers.isEmpty
                            ? const Center(
                                child: Text(
                                  'Nenhum dispositivo encontrado na rede local.\nAbra o menu lateral (≡) para ver seu ID e receber acesso.',
                                  textAlign: TextAlign.center,
                                  style: TextStyle(color: Colors.grey),
                                ),
                              )
                            : ListView.builder(
                                itemCount: groups.length,
                                itemBuilder: (context, gIdx) {
                                  final groupName = groups[gIdx];
                                  final items = _computers.where((c) => c.group == groupName).toList();
                                  return ExpansionTile(
                                    initiallyExpanded: true,
                                    title: Text('$groupName (${items.length})'),
                                    children: items.map((pc) {
                                      return Card(
                                        margin: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                                        child: ListTile(
                                          onTap: () => _promptPasswordAndConnect(pc),
                                          leading: Icon(
                                            Icons.desktop_windows,
                                            color: pc.isOnline ? Colors.greenAccent : Colors.grey,
                                          ),
                                          title: Row(
                                            children: [
                                              Flexible(
                                                child: Text(
                                                  pc.hostname,
                                                  overflow: TextOverflow.ellipsis,
                                                  style: const TextStyle(fontWeight: FontWeight.bold),
                                                ),
                                              ),
                                              const SizedBox(width: 8),
                                              if (pc.isLan)
                                                Container(
                                                  padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                                                  decoration: BoxDecoration(
                                                    color: Colors.green.withOpacity(0.2),
                                                    borderRadius: BorderRadius.circular(12),
                                                    border: Border.all(color: Colors.greenAccent),
                                                  ),
                                                  child: const Text(
                                                    'Online (LAN)',
                                                    style: TextStyle(fontSize: 11, color: Colors.greenAccent),
                                                  ),
                                                ),
                                            ],
                                          ),
                                          subtitle: Text('ID: ${pc.id}  •  IP: ${pc.lanIp ?? "-"}'),
                                          trailing: const Icon(Icons.chevron_right),
                                        ),
                                      );
                                    }).toList(),
                                  );
                                },
                              ),
                  ),
                ],
              ),
            ),
    );
  }
}