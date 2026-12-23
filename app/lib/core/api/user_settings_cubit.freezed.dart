// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'user_settings_cubit.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$UserSettings {

 String? get locale; double? get interfaceScale; AppThemeMode get themeMode; double get sidebarWidth; bool get sendOnEnter; bool get limitAnimatedImagesLoops; bool get readReceipts; bool get deleteExpiredContactRequests; bool get developerMode; bool get experimentalFeatures; int get defaultEmojiSkinTone; bool get generateLinkPreviews; DateTime? get dismissedVersionExpiry;
/// Create a copy of UserSettings
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$UserSettingsCopyWith<UserSettings> get copyWith => _$UserSettingsCopyWithImpl<UserSettings>(this as UserSettings, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as UserSettings;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is UserSettings&&(identical(other.locale, _this.locale) || other.locale == _this.locale)&&(identical(other.interfaceScale, _this.interfaceScale) || other.interfaceScale == _this.interfaceScale)&&(identical(other.themeMode, _this.themeMode) || other.themeMode == _this.themeMode)&&(identical(other.sidebarWidth, _this.sidebarWidth) || other.sidebarWidth == _this.sidebarWidth)&&(identical(other.sendOnEnter, _this.sendOnEnter) || other.sendOnEnter == _this.sendOnEnter)&&(identical(other.limitAnimatedImagesLoops, _this.limitAnimatedImagesLoops) || other.limitAnimatedImagesLoops == _this.limitAnimatedImagesLoops)&&(identical(other.readReceipts, _this.readReceipts) || other.readReceipts == _this.readReceipts)&&(identical(other.deleteExpiredContactRequests, _this.deleteExpiredContactRequests) || other.deleteExpiredContactRequests == _this.deleteExpiredContactRequests)&&(identical(other.developerMode, _this.developerMode) || other.developerMode == _this.developerMode)&&(identical(other.experimentalFeatures, _this.experimentalFeatures) || other.experimentalFeatures == _this.experimentalFeatures)&&(identical(other.defaultEmojiSkinTone, _this.defaultEmojiSkinTone) || other.defaultEmojiSkinTone == _this.defaultEmojiSkinTone)&&(identical(other.generateLinkPreviews, _this.generateLinkPreviews) || other.generateLinkPreviews == _this.generateLinkPreviews)&&(identical(other.dismissedVersionExpiry, _this.dismissedVersionExpiry) || other.dismissedVersionExpiry == _this.dismissedVersionExpiry));
}


@override
int get hashCode {
  final _this = this as UserSettings;
  return Object.hash(runtimeType,_this.locale,_this.interfaceScale,_this.themeMode,_this.sidebarWidth,_this.sendOnEnter,_this.limitAnimatedImagesLoops,_this.readReceipts,_this.deleteExpiredContactRequests,_this.developerMode,_this.experimentalFeatures,_this.defaultEmojiSkinTone,_this.generateLinkPreviews,_this.dismissedVersionExpiry);
}

@override
String toString() {
  final _this = this as UserSettings;
  return 'UserSettings(locale: ${_this.locale}, interfaceScale: ${_this.interfaceScale}, themeMode: ${_this.themeMode}, sidebarWidth: ${_this.sidebarWidth}, sendOnEnter: ${_this.sendOnEnter}, limitAnimatedImagesLoops: ${_this.limitAnimatedImagesLoops}, readReceipts: ${_this.readReceipts}, deleteExpiredContactRequests: ${_this.deleteExpiredContactRequests}, developerMode: ${_this.developerMode}, experimentalFeatures: ${_this.experimentalFeatures}, defaultEmojiSkinTone: ${_this.defaultEmojiSkinTone}, generateLinkPreviews: ${_this.generateLinkPreviews}, dismissedVersionExpiry: ${_this.dismissedVersionExpiry})';
}


}

/// @nodoc
abstract mixin class $UserSettingsCopyWith<$Res>  {
  factory $UserSettingsCopyWith(UserSettings value, $Res Function(UserSettings) _then) = _$UserSettingsCopyWithImpl;
@useResult
$Res call({
 String? locale, double? interfaceScale, AppThemeMode themeMode, double sidebarWidth, bool sendOnEnter, bool limitAnimatedImagesLoops, bool readReceipts, bool deleteExpiredContactRequests, bool developerMode, bool experimentalFeatures, int defaultEmojiSkinTone, bool generateLinkPreviews, DateTime? dismissedVersionExpiry
});




}
/// @nodoc
class _$UserSettingsCopyWithImpl<$Res>
    implements $UserSettingsCopyWith<$Res> {
  _$UserSettingsCopyWithImpl(this._self, this._then);

  final UserSettings _self;
  final $Res Function(UserSettings) _then;

/// Create a copy of UserSettings
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? locale = freezed,Object? interfaceScale = freezed,Object? themeMode = null,Object? sidebarWidth = null,Object? sendOnEnter = null,Object? limitAnimatedImagesLoops = null,Object? readReceipts = null,Object? deleteExpiredContactRequests = null,Object? developerMode = null,Object? experimentalFeatures = null,Object? defaultEmojiSkinTone = null,Object? generateLinkPreviews = null,Object? dismissedVersionExpiry = freezed,}) {
  return _then(UserSettings(
locale: freezed == locale ? _self.locale : locale // ignore: cast_nullable_to_non_nullable
as String?,interfaceScale: freezed == interfaceScale ? _self.interfaceScale : interfaceScale // ignore: cast_nullable_to_non_nullable
as double?,themeMode: null == themeMode ? _self.themeMode : themeMode // ignore: cast_nullable_to_non_nullable
as AppThemeMode,sidebarWidth: null == sidebarWidth ? _self.sidebarWidth : sidebarWidth // ignore: cast_nullable_to_non_nullable
as double,sendOnEnter: null == sendOnEnter ? _self.sendOnEnter : sendOnEnter // ignore: cast_nullable_to_non_nullable
as bool,limitAnimatedImagesLoops: null == limitAnimatedImagesLoops ? _self.limitAnimatedImagesLoops : limitAnimatedImagesLoops // ignore: cast_nullable_to_non_nullable
as bool,readReceipts: null == readReceipts ? _self.readReceipts : readReceipts // ignore: cast_nullable_to_non_nullable
as bool,deleteExpiredContactRequests: null == deleteExpiredContactRequests ? _self.deleteExpiredContactRequests : deleteExpiredContactRequests // ignore: cast_nullable_to_non_nullable
as bool,developerMode: null == developerMode ? _self.developerMode : developerMode // ignore: cast_nullable_to_non_nullable
as bool,experimentalFeatures: null == experimentalFeatures ? _self.experimentalFeatures : experimentalFeatures // ignore: cast_nullable_to_non_nullable
as bool,defaultEmojiSkinTone: null == defaultEmojiSkinTone ? _self.defaultEmojiSkinTone : defaultEmojiSkinTone // ignore: cast_nullable_to_non_nullable
as int,generateLinkPreviews: null == generateLinkPreviews ? _self.generateLinkPreviews : generateLinkPreviews // ignore: cast_nullable_to_non_nullable
as bool,dismissedVersionExpiry: freezed == dismissedVersionExpiry ? _self.dismissedVersionExpiry : dismissedVersionExpiry // ignore: cast_nullable_to_non_nullable
as DateTime?,
  ));
}

}



/// @nodoc


class _UserSettings implements UserSettings {
  const _UserSettings({this.locale, this.interfaceScale, this.themeMode = AppThemeMode.system, this.sidebarWidth = 240.0, this.sendOnEnter = false, this.limitAnimatedImagesLoops = false, this.readReceipts = true, this.deleteExpiredContactRequests = false, this.developerMode = false, this.experimentalFeatures = false, this.defaultEmojiSkinTone = 0, this.generateLinkPreviews = true, this.dismissedVersionExpiry});
  

@override final  String? locale;
@override final  double? interfaceScale;
@override@JsonKey() final  AppThemeMode themeMode;
@override@JsonKey() final  double sidebarWidth;
@override@JsonKey() final  bool sendOnEnter;
@override@JsonKey() final  bool limitAnimatedImagesLoops;
@override@JsonKey() final  bool readReceipts;
@override@JsonKey() final  bool deleteExpiredContactRequests;
@override@JsonKey() final  bool developerMode;
@override@JsonKey() final  bool experimentalFeatures;
@override@JsonKey() final  int defaultEmojiSkinTone;
@override@JsonKey() final  bool generateLinkPreviews;
@override final  DateTime? dismissedVersionExpiry;

/// Create a copy of UserSettings
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
_$UserSettingsCopyWith<_UserSettings> get copyWith => __$UserSettingsCopyWithImpl<_UserSettings>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is _UserSettings&&(identical(other.locale, locale) || other.locale == locale)&&(identical(other.interfaceScale, interfaceScale) || other.interfaceScale == interfaceScale)&&(identical(other.themeMode, themeMode) || other.themeMode == themeMode)&&(identical(other.sidebarWidth, sidebarWidth) || other.sidebarWidth == sidebarWidth)&&(identical(other.sendOnEnter, sendOnEnter) || other.sendOnEnter == sendOnEnter)&&(identical(other.limitAnimatedImagesLoops, limitAnimatedImagesLoops) || other.limitAnimatedImagesLoops == limitAnimatedImagesLoops)&&(identical(other.readReceipts, readReceipts) || other.readReceipts == readReceipts)&&(identical(other.deleteExpiredContactRequests, deleteExpiredContactRequests) || other.deleteExpiredContactRequests == deleteExpiredContactRequests)&&(identical(other.developerMode, developerMode) || other.developerMode == developerMode)&&(identical(other.experimentalFeatures, experimentalFeatures) || other.experimentalFeatures == experimentalFeatures)&&(identical(other.defaultEmojiSkinTone, defaultEmojiSkinTone) || other.defaultEmojiSkinTone == defaultEmojiSkinTone)&&(identical(other.generateLinkPreviews, generateLinkPreviews) || other.generateLinkPreviews == generateLinkPreviews)&&(identical(other.dismissedVersionExpiry, dismissedVersionExpiry) || other.dismissedVersionExpiry == dismissedVersionExpiry));
}


@override
int get hashCode {
    return Object.hash(runtimeType,locale,interfaceScale,themeMode,sidebarWidth,sendOnEnter,limitAnimatedImagesLoops,readReceipts,deleteExpiredContactRequests,developerMode,experimentalFeatures,defaultEmojiSkinTone,generateLinkPreviews,dismissedVersionExpiry);
}

@override
String toString() {
    return 'UserSettings(locale: $locale, interfaceScale: $interfaceScale, themeMode: $themeMode, sidebarWidth: $sidebarWidth, sendOnEnter: $sendOnEnter, limitAnimatedImagesLoops: $limitAnimatedImagesLoops, readReceipts: $readReceipts, deleteExpiredContactRequests: $deleteExpiredContactRequests, developerMode: $developerMode, experimentalFeatures: $experimentalFeatures, defaultEmojiSkinTone: $defaultEmojiSkinTone, generateLinkPreviews: $generateLinkPreviews, dismissedVersionExpiry: $dismissedVersionExpiry)';
}


}

/// @nodoc
abstract mixin class _$UserSettingsCopyWith<$Res> implements $UserSettingsCopyWith<$Res> {
  factory _$UserSettingsCopyWith(_UserSettings value, $Res Function(_UserSettings) _then) = __$UserSettingsCopyWithImpl;
@override @useResult
$Res call({
 String? locale, double? interfaceScale, AppThemeMode themeMode, double sidebarWidth, bool sendOnEnter, bool limitAnimatedImagesLoops, bool readReceipts, bool deleteExpiredContactRequests, bool developerMode, bool experimentalFeatures, int defaultEmojiSkinTone, bool generateLinkPreviews, DateTime? dismissedVersionExpiry
});




}
/// @nodoc
class __$UserSettingsCopyWithImpl<$Res>
    implements _$UserSettingsCopyWith<$Res> {
  __$UserSettingsCopyWithImpl(this._self, this._then);

  final _UserSettings _self;
  final $Res Function(_UserSettings) _then;

/// Create a copy of UserSettings
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? locale = freezed,Object? interfaceScale = freezed,Object? themeMode = null,Object? sidebarWidth = null,Object? sendOnEnter = null,Object? limitAnimatedImagesLoops = null,Object? readReceipts = null,Object? deleteExpiredContactRequests = null,Object? developerMode = null,Object? experimentalFeatures = null,Object? defaultEmojiSkinTone = null,Object? generateLinkPreviews = null,Object? dismissedVersionExpiry = freezed,}) {
  return _then(_UserSettings(
locale: freezed == locale ? _self.locale : locale // ignore: cast_nullable_to_non_nullable
as String?,interfaceScale: freezed == interfaceScale ? _self.interfaceScale : interfaceScale // ignore: cast_nullable_to_non_nullable
as double?,themeMode: null == themeMode ? _self.themeMode : themeMode // ignore: cast_nullable_to_non_nullable
as AppThemeMode,sidebarWidth: null == sidebarWidth ? _self.sidebarWidth : sidebarWidth // ignore: cast_nullable_to_non_nullable
as double,sendOnEnter: null == sendOnEnter ? _self.sendOnEnter : sendOnEnter // ignore: cast_nullable_to_non_nullable
as bool,limitAnimatedImagesLoops: null == limitAnimatedImagesLoops ? _self.limitAnimatedImagesLoops : limitAnimatedImagesLoops // ignore: cast_nullable_to_non_nullable
as bool,readReceipts: null == readReceipts ? _self.readReceipts : readReceipts // ignore: cast_nullable_to_non_nullable
as bool,deleteExpiredContactRequests: null == deleteExpiredContactRequests ? _self.deleteExpiredContactRequests : deleteExpiredContactRequests // ignore: cast_nullable_to_non_nullable
as bool,developerMode: null == developerMode ? _self.developerMode : developerMode // ignore: cast_nullable_to_non_nullable
as bool,experimentalFeatures: null == experimentalFeatures ? _self.experimentalFeatures : experimentalFeatures // ignore: cast_nullable_to_non_nullable
as bool,defaultEmojiSkinTone: null == defaultEmojiSkinTone ? _self.defaultEmojiSkinTone : defaultEmojiSkinTone // ignore: cast_nullable_to_non_nullable
as int,generateLinkPreviews: null == generateLinkPreviews ? _self.generateLinkPreviews : generateLinkPreviews // ignore: cast_nullable_to_non_nullable
as bool,dismissedVersionExpiry: freezed == dismissedVersionExpiry ? _self.dismissedVersionExpiry : dismissedVersionExpiry // ignore: cast_nullable_to_non_nullable
as DateTime?,
  ));
}


}

// dart format on
