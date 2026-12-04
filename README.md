# AcessoLP

Solução multiplataforma de **acesso remoto seguro e de baixa latência** para **Windows** e **Android**, desenvolvida com núcleo de rede e criptografia em **Rust** e interface gráfica nativa em **Flutter**.

O **AcessoLP** permite tanto **controlar** computadores e dispositivos remotos quanto **receber conexões** de forma bidirecional, operando diretamente em rede local (LAN) com descoberta automática ou via servidor de intermediação (Rendezvous/Relay) pela internet.

---

## Principais Recursos

- **Conexão Bidirecional (Windows ↔ Android):** Controle dispositivos Windows ou Android a partir de qualquer uma das plataformas.
- **Segurança Criptográfica Ponta a Ponta:** Transporte sobre **QUIC / TLS 1.3** (`quinn` + `rustls`) com autenticação de chave assimétrica via **SPAKE2** — a senha nunca trafega em texto claro pela rede.
- **Identidade Persistente & Acesso Fácil:**
  - Geração automática de **ID fixo** único armazenado localmente em disco (`acessolp_device.json`).
  - **Senha temporária aleatória** renovável a qualquer momento.
  - Modo **Acesso Fácil (Senha Padrão)** persistente para acesso desassistido.
- **Descoberta Automática na Rede Local (mDNS):** Localiza dispositivos ativos na mesma rede (`Online (LAN)`) sem necessidade de configuração manual de IP.
- **Controle e Produtividade:**
  - Captura multi-monitor e suporte a sessões privilegiadas no Windows (`Winlogon` / `UAC` e envio de `Ctrl+Alt+Del`).
  - Modo *Somente Visualização* (*View-Only*).
  - Sincronização de área de transferência (*Clipboard*) e transferência de arquivos verificada por **SHA-256**.
- **Instalador Windows Automatizado:** Empacotado via **Inno Setup** (`AcessoLP-Setup.exe`) com liberação automática da porta `UDP 45890` no Firewall do Windows.

---

## Arquitetura do Projeto

```text
acessolp/
├── crates/
│   ├── acessolp-core/      # Motor principal em Rust (QUIC, SPAKE2, mDNS, FFI C-ABI)
│   ├── acessolp-agent/     # Serviço/Agente nativo Windows (captura de tela, input, Winlogon)
│   └── acessolp-server/    # Servidor STUN / Rendezvous / Relay para conexões externas
├── app/                    # Interface gráfica multiplataforma em Flutter (Windows & Android)
├── installer/              # Script Inno Setup para geração do AcessoLP-Setup.exe
└── .github/workflows/      # Pipeline CI/CD automatizado no GitHub Actions
