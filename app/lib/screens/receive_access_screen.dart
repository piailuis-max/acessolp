import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../bridge/acessolp_bridge.dart';

class ReceiveAccessScreen extends StatefulWidget {
  final HostSessionInfo hostInfo;
  const ReceiveAccessScreen({super.key, required this.hostInfo});

  @override
  State<ReceiveAccessScreen> createState() => _ReceiveAccessScreenState();
}

class _ReceiveAccessScreenState extends State<ReceiveAccessScreen> {
  late String _tempPassword;
  late bool _easyAccessEnabled;
  late TextEditingController _defaultPassController;
  bool _obscureDefault = true;

  @override
  void initState() {
    super.initState();
    _tempPassword = widget.hostInfo.tempPassword;
    _easyAccessEnabled = widget.hostInfo.easyEnabled;
    _defaultPassController = TextEditingController(text: widget.hostInfo.easyPassword);
  }

  void _copy(String label, String value) {
    Clipboard.setData(ClipboardData(text: value));
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text('$label copiado!'), duration: const Duration(seconds: 2)),
    );
  }

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Card(
            child: Padding(
              padding: const EdgeInsets.all(18),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Row(
                    children: [
                      Icon(Icons.podcasts, color: Colors.greenAccent),
                      SizedBox(width: 8),
                      Text(
                        'Pronto para Receber Conexão',
                        style: TextStyle(fontSize: 17, fontWeight: FontWeight.bold),
                      ),
                    ],
                  ),
                  const SizedBox(height: 6),
                  const Text(
                    'Seu ID é permanente neste dispositivo e não muda ao fechar o app.',
                    style: TextStyle(color: Colors.grey, fontSize: 13),
                  ),
                  const Divider(height: 28),
                  const Text('Seu ID Fixo de Acesso', style: TextStyle(color: Colors.grey, fontSize: 12)),
                  const SizedBox(height: 4),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      SelectableText(
                        widget.hostInfo.id,
                        style: const TextStyle(
                          fontSize: 28,
                          fontWeight: FontWeight.bold,
                          letterSpacing: 2,
                          color: Color(0xFF00B4D8),
                        ),
                      ),
                      IconButton.filledTonal(
                        tooltip: 'Copiar ID',
                        onPressed: () => _copy('ID', widget.hostInfo.id),
                        icon: const Icon(Icons.copy),
                      ),
                    ],
                  ),
                  const SizedBox(height: 18),
                  const Text('Senha Aleatória (Temporária)', style: TextStyle(color: Colors.grey, fontSize: 12)),
                  const SizedBox(height: 4),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      SelectableText(
                        _tempPassword,
                        style: const TextStyle(
                          fontSize: 26,
                          fontWeight: FontWeight.bold,
                          letterSpacing: 3,
                        ),
                      ),
                      Row(
                        children: [
                          IconButton.filledTonal(
                            tooltip: 'Gerar nova senha aleatória',
                            onPressed: () {
                              final renewed = AcessoLpBridge.instance.updateHostPasswords(
                                fixedEasyPassword: _defaultPassController.text,
                                easyEnabled: _easyAccessEnabled,
                                renewTemp: true,
                              );
                              setState(() => _tempPassword = renewed);
                            },
                            icon: const Icon(Icons.refresh),
                          ),
                          const SizedBox(width: 8),
                          IconButton.filledTonal(
                            tooltip: 'Copiar Senha',
                            onPressed: () => _copy('Senha', _tempPassword),
                            icon: const Icon(Icons.copy),
                          ),
                        ],
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 16),
          Card(
            child: Padding(
              padding: const EdgeInsets.all(18),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: const Text(
                      'Acesso Fácil (Senha Padrão)',
                      style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
                    ),
                    subtitle: const Text(
                      'Salva uma senha fixa permanente mesmo fechando o aplicativo.',
                      style: TextStyle(fontSize: 12),
                    ),
                    value: _easyAccessEnabled,
                    onChanged: (val) {
                      setState(() => _easyAccessEnabled = val);
                      AcessoLpBridge.instance.updateHostPasswords(
                        fixedEasyPassword: _defaultPassController.text,
                        easyEnabled: val,
                      );
                    },
                  ),
                  if (_easyAccessEnabled) ...[
                    const SizedBox(height: 12),
                    TextField(
                      controller: _defaultPassController,
                      obscureText: _obscureDefault,
                      decoration: InputDecoration(
                        labelText: 'Senha Padrão Salva',
                        border: const OutlineInputBorder(),
                        suffixIcon: IconButton(
                          icon: Icon(_obscureDefault ? Icons.visibility : Icons.visibility_off),
                          onPressed: () => setState(() => _obscureDefault = !_obscureDefault),
                        ),
                      ),
                    ),
                    const SizedBox(height: 12),
                    SizedBox(
                      width: double.infinity,
                      child: FilledButton.icon(
                        onPressed: () {
                          final pass = _defaultPassController.text.trim();
                          if (pass.length < 4) {
                            ScaffoldMessenger.of(context).showSnackBar(
                              const SnackBar(content: Text('Digite pelo menos 4 caracteres.')),
                            );
                            return;
                          }
                          AcessoLpBridge.instance.updateHostPasswords(
                            fixedEasyPassword: pass,
                            easyEnabled: true,
                          );
                          ScaffoldMessenger.of(context).showSnackBar(
                            const SnackBar(content: Text('Senha padrão salva permanentemente!')),
                          );
                        },
                        icon: const Icon(Icons.save),
                        label: const Text('Salvar Senha Padrão'),
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
