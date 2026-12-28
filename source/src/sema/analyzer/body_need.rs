use crate::parser::SourceSpan;
use crate::sema::profile::{BodyAccess, BodyNeedSummary, BodyTarget};
use crate::sema::schema::CapabilityMeta;

use super::AnalyzeState;
use super::support::{ExprAnalysis, ObjectOrigin};

impl<'a> AnalyzeState<'a> {
  pub(super) fn merge_body_access_for_path(
    &self,
    body_need: &mut BodyNeedSummary,
    path: Option<&[String]>,
  ) {
    if let Some(path) = path
      && let Some((target, access)) = self.schema.body_access_for_path(path)
    {
      body_need.merge_target(target, access);
    }
  }

  pub(super) fn merge_body_access_for_origin(
    &self,
    body_need: &mut BodyNeedSummary,
    origin: Option<ObjectOrigin>,
    field: &str,
    span: SourceSpan,
  ) {
    let Some(origin) = origin else {
      return;
    };
    match (origin, field) {
      (ObjectOrigin::RequestBody, "Size") => {
        body_need.merge_target(BodyTarget::Request, BodyAccess::SizeOnly)
      }
      (ObjectOrigin::ResponseBody, "Size") => {
        body_need.merge_target(BodyTarget::Response, BodyAccess::SizeOnly)
      }
      (ObjectOrigin::RequestBody, "Bytes" | "Text" | "IsTruncated") => {
        body_need.merge_target(BodyTarget::Request, BodyAccess::PrefixBytes)
      }
      (ObjectOrigin::ResponseBody, "Bytes" | "Text" | "IsTruncated") => {
        body_need.merge_target(BodyTarget::Response, BodyAccess::PrefixBytes)
      }
      (ObjectOrigin::Stream, "Payload") => {
        body_need.merge_target(BodyTarget::Stream, BodyAccess::PrefixBytes)
      }
      _ => {
        let _ = span;
      }
    }
  }

  pub(super) fn body_need_for_consumed_analysis(&self, analysis: &ExprAnalysis) -> BodyNeedSummary {
    let mut body_need = analysis.body_need;
    // Whole values expose their descendants. A member receiver alone does not:
    // preserve its origin/path until a result or an opaque consumer uses it.
    let target = analysis.origin.and_then(|origin| match origin {
      ObjectOrigin::Request | ObjectOrigin::RequestHttp => Some(BodyTarget::Request),
      ObjectOrigin::Response | ObjectOrigin::ResponseHttp => Some(BodyTarget::Response),
      ObjectOrigin::Stream => Some(BodyTarget::Stream),
      _ => origin.body_target(),
    });
    if let Some(target) = target {
      body_need.merge_target(target, BodyAccess::PrefixBytes);
    }
    if let Some(path) = &analysis.path {
      body_need = body_need.merge(self.schema.body_need_for_subtree(path));
    }
    body_need
  }

  pub(super) fn merge_body_access_for_method(
    &self,
    body_need: &mut BodyNeedSummary,
    origin: Option<ObjectOrigin>,
    capability: &CapabilityMeta,
  ) {
    let Some(origin) = origin else {
      return;
    };
    let Some(target) = origin.body_target() else {
      return;
    };
    body_need.merge_target(target, capability.body_access);
  }
}
