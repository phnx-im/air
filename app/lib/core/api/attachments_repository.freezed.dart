// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'attachments_repository.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$UiAttachmentStatus {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is UiAttachmentStatus);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'UiAttachmentStatus()';
}


}

/// @nodoc
class $UiAttachmentStatusCopyWith<$Res>  {
$UiAttachmentStatusCopyWith(UiAttachmentStatus _, $Res Function(UiAttachmentStatus) __);
}



/// @nodoc


class UiAttachmentStatus_Pending extends UiAttachmentStatus {
  const UiAttachmentStatus_Pending(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is UiAttachmentStatus_Pending);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'UiAttachmentStatus.pending()';
}


}




/// @nodoc


class UiAttachmentStatus_Downloading extends UiAttachmentStatus {
  const UiAttachmentStatus_Downloading(this.field0): super._();
  

 final  BigInt field0;

/// Create a copy of UiAttachmentStatus
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$UiAttachmentStatus_DownloadingCopyWith<UiAttachmentStatus_Downloading> get copyWith => _$UiAttachmentStatus_DownloadingCopyWithImpl<UiAttachmentStatus_Downloading>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is UiAttachmentStatus_Downloading&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'UiAttachmentStatus.downloading(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $UiAttachmentStatus_DownloadingCopyWith<$Res> implements $UiAttachmentStatusCopyWith<$Res> {
  factory $UiAttachmentStatus_DownloadingCopyWith(UiAttachmentStatus_Downloading value, $Res Function(UiAttachmentStatus_Downloading) _then) = _$UiAttachmentStatus_DownloadingCopyWithImpl;
@useResult
$Res call({
 BigInt field0
});




}
/// @nodoc
class _$UiAttachmentStatus_DownloadingCopyWithImpl<$Res>
    implements $UiAttachmentStatus_DownloadingCopyWith<$Res> {
  _$UiAttachmentStatus_DownloadingCopyWithImpl(this._self, this._then);

  final UiAttachmentStatus_Downloading _self;
  final $Res Function(UiAttachmentStatus_Downloading) _then;

/// Create a copy of UiAttachmentStatus
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(UiAttachmentStatus_Downloading(
null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as BigInt,
  ));
}


}

/// @nodoc


class UiAttachmentStatus_Uploading extends UiAttachmentStatus {
  const UiAttachmentStatus_Uploading(this.field0): super._();
  

 final  BigInt field0;

/// Create a copy of UiAttachmentStatus
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$UiAttachmentStatus_UploadingCopyWith<UiAttachmentStatus_Uploading> get copyWith => _$UiAttachmentStatus_UploadingCopyWithImpl<UiAttachmentStatus_Uploading>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is UiAttachmentStatus_Uploading&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'UiAttachmentStatus.uploading(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $UiAttachmentStatus_UploadingCopyWith<$Res> implements $UiAttachmentStatusCopyWith<$Res> {
  factory $UiAttachmentStatus_UploadingCopyWith(UiAttachmentStatus_Uploading value, $Res Function(UiAttachmentStatus_Uploading) _then) = _$UiAttachmentStatus_UploadingCopyWithImpl;
@useResult
$Res call({
 BigInt field0
});




}
/// @nodoc
class _$UiAttachmentStatus_UploadingCopyWithImpl<$Res>
    implements $UiAttachmentStatus_UploadingCopyWith<$Res> {
  _$UiAttachmentStatus_UploadingCopyWithImpl(this._self, this._then);

  final UiAttachmentStatus_Uploading _self;
  final $Res Function(UiAttachmentStatus_Uploading) _then;

/// Create a copy of UiAttachmentStatus
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(UiAttachmentStatus_Uploading(
null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as BigInt,
  ));
}


}

/// @nodoc


class UiAttachmentStatus_Completed extends UiAttachmentStatus {
  const UiAttachmentStatus_Completed(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is UiAttachmentStatus_Completed);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'UiAttachmentStatus.completed()';
}


}




/// @nodoc


class UiAttachmentStatus_DownloadFailed extends UiAttachmentStatus {
  const UiAttachmentStatus_DownloadFailed(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is UiAttachmentStatus_DownloadFailed);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'UiAttachmentStatus.downloadFailed()';
}


}




/// @nodoc


class UiAttachmentStatus_UploadFailed extends UiAttachmentStatus {
  const UiAttachmentStatus_UploadFailed(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is UiAttachmentStatus_UploadFailed);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'UiAttachmentStatus.uploadFailed()';
}


}




/// @nodoc


class UiAttachmentStatus_NotFound extends UiAttachmentStatus {
  const UiAttachmentStatus_NotFound(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is UiAttachmentStatus_NotFound);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'UiAttachmentStatus.notFound()';
}


}




// dart format on
