import 'package:flutter/material.dart';
import '../bridge/acessolp_bridge.dart';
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

  @override
  void initState() {
    super.initState();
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

  Future<void> _openSession(ComputerItem target, {String? password}) async {
    final ok = await AcessoLpBridge.instance.connect(
      id: target.id,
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
    }
  }

  @override
  Widget build(BuildContext context) {
    final groups = _computers.map((c) => c.group).toSet().toList();

    return Scaffold(
      appBar: AppBar(
        title: const Row(
          children: [
            Icon(Icons.shield_outlined, color: Color(0xFF00B4D8)),
            SizedBox(width: 10),
            Text('AcessoLP', style: TextStyle(fontWeight: FontWeight.bold)),
          ],
        ),
        actions: [
          IconButton(
            tooltip: 'Atualizar lista',
            onPressed: _loadComputers,
            icon: const Icon(Icons.refresh),
          ),
        ],
      ),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // Card de Acesso Fácil (ID + Senha sem tráfego de senha na rede)
            Card(
              child: Padding(
                padding: const EdgeInsets.all(14),
                child: Wrap(
                  spacing: 12,
                  runSpacing: 12,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    SizedBox(
                      width: 200,
                      child: TextField(
                        controller: _idController,
                        decoration: const InputDecoration(
                          labelText: 'ID do Computador',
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
                        if (_idController.text.isEmpty) return;
                        _openSession(
                          ComputerItem(
                            id: _idController.text.trim(),
                            hostname: 'Acesso Direto (${_idController.text.trim()})',
                            group: 'Avulso',
                            version: '0.1.0',
                            isOnline: true,
                          ),
                          password: _passController.text,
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
                              child: InkWell(
                                onDoubleTap: () => _openSession(pc),
                                onTap: () => _openSession(pc),
                                child: ListTile(
                                  leading: Icon(
                                    Icons.desktop_windows,
                                    color: pc.isOnline ? Colors.greenAccent : Colors.grey,
                                  ),
                                  title: Row(
                                    children: [
                                      Text(pc.hostname, style: const TextStyle(fontWeight: FontWeight.bold)),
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
                                  subtitle: Text('ID: ${pc.id}  •  v${pc.version}'),
                                  trailing: const Icon(Icons.chevron_right),
                                ),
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
