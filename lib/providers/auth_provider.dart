import 'package:flutter/foundation.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import '../src/rust/api/bilibili.dart' as bilibili;

/// 登录状态枚举
enum LoginState {
  initializing, // 初始化中检查登录状态
  initial, // 初始状态 (未登录)
  loading, // 加载中 (生成二维码)
  qrGenerated, // 二维码已生成
  waiting, // 等待扫码
  scanned, // 已扫码，等待确认
  success, // 登录成功
  expired, // 二维码已过期
  error, // 错误
}

/// Bilibili 登录状态管理
class AuthProvider extends ChangeNotifier {
  LoginState _state = LoginState.initializing;
  String? _qrcodeUrl;
  String? _qrcodeKey;
  String? _errorMessage;
  bool _isInitialized = false;
  
  // 使用安全存储
  static const _storage = FlutterSecureStorage(
    aOptions: AndroidOptions(
      encryptedSharedPreferences: true,
    ),
  );
  static const _cookieKey = 'bilibili_cookies';
  
  // 构造函数：自动初始化
  AuthProvider() {
    initialize();
  }
  
  // Getters
  LoginState get state => _state;
  String? get qrcodeUrl => _qrcodeUrl;
  String? get qrcodeKey => _qrcodeKey;
  String? get errorMessage => _errorMessage;

  bool get isLoggedIn => _state == LoginState.success;

  /// 初始化 - 检查是否已登录
  Future<void> initialize() async {
    // 防止重复初始化
    if (_isInitialized) return;
    _isInitialized = true;
    
    _state = LoginState.initializing;
    notifyListeners();
    
    try {
      // 添加延迟确保UI已准备好
      await Future.delayed(const Duration(milliseconds: 500));
      
      // Load from Secure Storage
      final cookies = await _storage.read(key: _cookieKey);

      if (cookies != null && cookies.isNotEmpty) {
        if (kDebugMode) {
          print('✅ 从 Keystore 加载 Cookie (长度: ${cookies.length})');
          if (cookies.contains('ac_time_value=')) {
            print('✅ 加载的 Cookie 包含 ac_time_value');
          } else {
            print('⚠️ 加载的 Cookie 不包含 ac_time_value！');
          }
        }
        
        try {
          // 让后端加载并检查是否需要刷新
          final newCookies = await bilibili.loadAndRefreshCookies(cookieData: cookies);
          
          if (newCookies != null) {
            if (kDebugMode) {
              print('♻️ Cookie 已刷新，更新 Keystore');
            }
            // 保存新的 Cookie
            await _storage.write(key: _cookieKey, value: newCookies);
            _state = LoginState.success;
          } else {
            if (kDebugMode) {
              print('✅ Cookie 有效且无需刷新');
            }
            _state = LoginState.success;
          }
        } catch (e) {
          // 如果后端报错（比如 -101 未登录），说明 Cookie 失效
          if (kDebugMode) {
            print('❌ Cookie 已失效: $e');
          }
          _state = LoginState.initial;
          // 清除失效的 Cookie
          await _storage.delete(key: _cookieKey);
        }
      } else {
        _state = LoginState.initial;
        if (kDebugMode) {
          print('ℹ️ 未找到已保存的登录信息');
        }
      }
      notifyListeners();
    } catch (e) {
      _state = LoginState.initial;
      _errorMessage = e.toString();
      if (kDebugMode) {
        print('❌ 初始化失败: $e');
      }
      notifyListeners();
    }
  }

  /// 生成登录二维码
  Future<void> generateQrcode() async {
    _state = LoginState.loading;
    _errorMessage = null;
    notifyListeners();

    try {
      final qrData = await bilibili.generateQrcode();
      _qrcodeUrl = qrData.url;
      _qrcodeKey = qrData.qrcodeKey;
      _state = LoginState.qrGenerated;
      if (kDebugMode) {
        print('✅ 二维码生成成功');
      }
      notifyListeners();

      // 开始轮询
      _startPolling();
    } catch (e) {
      _state = LoginState.error;
      _errorMessage = e.toString();
      if (kDebugMode) {
        print('❌ 二维码生成失败: $e');
      }
      notifyListeners();
    }
  }

  /// 开始轮询登录状态
  void _startPolling() {
    Future.doWhile(() async {
      if (_qrcodeKey == null ||
          _state == LoginState.success ||
          _state == LoginState.expired ||
          _state == LoginState.error) {
        return false;
      }

      await Future.delayed(const Duration(seconds: 2));

      try {
        final status = await bilibili.pollQrcodeStatus(qrcodeKey: _qrcodeKey!);

        switch (status.code) {
          case 0: // 等待扫码
            _state = LoginState.waiting;
            break;
          case 1: // 已扫码，等待确认
            _state = LoginState.scanned;
            if (kDebugMode) {
              print('✅ 已扫码，等待确认');
            }
            break;
          case 2: // 登录成功
            _state = LoginState.success;
            // 保存 Cookie 到安全存储
            try {
              final cookies = await bilibili.exportCookies();
              if (kDebugMode) {
                print('📦 导出的 Cookie (长度: ${cookies.length})');
                if (cookies.contains('ac_time_value=')) {
                  print('✅ Cookie 包含 ac_time_value (refresh_token)');
                } else {
                  print('⚠️ Cookie 不包含 ac_time_value！');
                }
              }
              await _storage.write(key: _cookieKey, value: cookies);
              if (kDebugMode) {
                print('🎉 登录成功！Cookie 已安全保存到 Keystore');
              }
            } catch (e) {
              if (kDebugMode) {
                print('⚠️ Cookie 保存失败: $e');
              }
            }
            break;
          case 3: // 二维码已过期
            _state = LoginState.expired;
            return false;
          case -1: // 错误
            _state = LoginState.error;
            _errorMessage = status.message;
            return false;
          default:
            break;
        }

        notifyListeners();
        return true;
      } catch (e) {
        _state = LoginState.error;
        _errorMessage = e.toString();
        notifyListeners();
        return false;
      }
    });
  }

  /// 重新开始登录
  void retry() {
    _state = LoginState.initial;
    _qrcodeUrl = null;
    _qrcodeKey = null;
    _errorMessage = null;
    notifyListeners();
  }

  /// 登出
  Future<void> logout() async {
    try {
      if (kDebugMode) {
        print('🚪 开始退出登录...');
      }
      
      // 1. 先调用 B站 API 注销登录 Token（使 SESSDATA 失效）
      try {
        await bilibili.logout();
        if (kDebugMode) {
          print('✅ 已在服务器端注销登录 Token');
        }
      } catch (e) {
        // 即使服务器注销失败也继续本地清理
        if (kDebugMode) {
          print('⚠️ 服务器注销失败（继续本地清理）: $e');
        }
      }
      
      // 2. 清除安全存储中的 Cookie
      await _storage.delete(key: _cookieKey);
      
      // 3. 清除客户端 Cookie
      await bilibili.clearCookies();
      
      // 4. 重置状态
      _state = LoginState.initial;
      _qrcodeUrl = null;
      _qrcodeKey = null;
      _errorMessage = null;
      
      if (kDebugMode) {
        print('✅ 已登出，Cookie 已从 Keystore 清除');
      }
      notifyListeners();
    } catch (e) {
      _errorMessage = e.toString();
      if (kDebugMode) {
        print('❌ 登出失败: $e');
      }
      notifyListeners();
    }
  }

  /// 获取状态文本
  String getStatusText() {
    switch (_state) {
      case LoginState.initializing:
        return '正在检查登录状态...';
      case LoginState.initial:
        return '点击下方按钮开始登录';
      case LoginState.loading:
        return '正在生成二维码...';
      case LoginState.qrGenerated:
        return '请使用 Bilibili App 扫码登录';
      case LoginState.waiting:
        return '等待扫码...';
      case LoginState.scanned:
        return '已扫码，请在手机上确认登录';
      case LoginState.success:
        return '登录成功！';
      case LoginState.expired:
        return '二维码已过期，请重新生成';
      case LoginState.error:
        return '登录失败: $_errorMessage';
    }
  }
}
