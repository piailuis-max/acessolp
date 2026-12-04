import 'package:flutter/material.dart';
import '../bridge/acessolp_bridge.dart';

class FileManagerDrawer extends StatefulWidget {
  const FileManagerDrawer({super.key});

  @override
  State<FileManagerDrawer> createState() => _FileManagerDrawerState();
}

class _FileManagerDrawerState extends State<FileManagerDrawer> {
  String _extFilter = 'Todos';
  final List<FileTransferTask> _queue = [
    FileTransferTask(
      id: '1',
      fileName: 'Relatorio_Sistema.pdf',
      isUpload: false,
      progress: 1.0,
      status: 'Concluído (SHA-256 OK)',
    ),
    FileTransferTask(
      id: '2',
      fileName: 'Instalador_Atualizacao.exe',
      isUpload: true,
      progress: 0.65,
      status: 'Enviando...',
    ),
  ];

  @override
  Widget build(BuildContext context) {
    final extensions = ['Todos', '.pdf', '.exe', '.zip', '.png'];
    final filtered = _extFilter == 'Todos'
        ? _queue
        : _queue.where((t) => t.fileName.toLowerCase().endsWith(_extFilter)).toList();

    return Drawer(
      width: 380,
      child: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  const Text(
                    'Gerenciador de Arquivos',
                    style: TextStyle(fontSize: 17, fontWeight: FontWeight.bold),
                  ),
                  DropdownButton<String>(
                    value: _extFilter,
                    items: extensions
                        .map((e) => DropdownMenuItem(value: e, child: Text(e)))
                        .toList(),
                    onChanged: (val) => setState(() => _extFilter = val ?? 'Todos'),
                  ),
                ],
              ),
              const Divider(),
              Row(
                children: [
                  Expanded(
                    child: OutlinedButton.icon(
                      onPressed: () {
                        setState(() {
                          _queue.add(FileTransferTask(
                            id: DateTime.now().millisecondsSinceEpoch.toString(),
                            fileName: 'Documento_Envio.pdf',
                            isUpload: true,
                            progress: 0.2,
                            status: 'Enviando...',
                          ));
                        });
                      },
                      icon: const Icon(Icons.upload_file),
                      label: const Text('Enviar Arquivo'),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: OutlinedButton.icon(
                      onPressed: () {},
                      icon: const Icon(Icons.download),
                      label: const Text('Receber'),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 16),
              const Text('Fila de Transferências', style: TextStyle(fontWeight: FontWeight.w600)),
              const SizedBox(height: 8),
              Expanded(
                child: ListView.builder(
                  itemCount: filtered.length,
                  itemBuilder: (context, idx) {
                    final task = filtered[idx];
                    return Card(
                      child: ListTile(
                        leading: Icon(task.isUpload ? Icons.arrow_upward : Icons.arrow_downward),
                        title: Text(task.fileName, overflow: TextOverflow.ellipsis),
                        subtitle: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            const SizedBox(height: 4),
                            LinearProgressIndicator(value: task.progress),
                            const SizedBox(height: 4),
                            Text(task.status, style: const TextStyle(fontSize: 11)),
                          ],
                        ),
                        trailing: task.progress < 1.0 && task.status != 'Cancelado'
                            ? IconButton(
                                icon: const Icon(Icons.cancel, color: Colors.redAccent),
                                tooltip: 'Cancelar transferência',
                                onPressed: () => setState(() => task.status = 'Cancelado'),
                              )
                            : const Icon(Icons.verified, color: Colors.greenAccent, size: 18),
                      ),
                    );
                  },
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
