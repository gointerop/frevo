// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/properties/bind/{Binder,JavaBeanBinder,AggregateBinder,IndexedElementsBinder,CollectionBinder,ArrayBinder,MapBinder}.java,
// .../boot/context/properties/bind/handler/IgnoreTopLevelConverterNotFoundBindHandler.java
// and .../boot/context/properties/ConfigurationPropertiesBinder.java (`getBindHandler`,
// `ConfigurationPropertiesBindHandler`) at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4.
// Original work Copyright 2012-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the target classes are descriptor tables instead of
// reflection, objects are value trees instead of mutable instances (a value bound into an
// existing object is that object for the setter-less check), the bind handlers are the two the
// starter uses, and only the data-object binder for JavaBeans is ported.

//! The binder (design.md section 5.2): the starter's properties objects bound over the final
//! property sources as Spring Boot 3.5.14's `Binder` binds them.
//!
//! Per name, in the order of `Binder.bindObject`:
//!
//! 1. The first source with a value for the name by the relaxed rules is the property. A
//!    `@ConfigurationProperties` class bound by `ConfigurationPropertiesBinder` is never read
//!    as a value of its own (`NO_DIRECT_PROPERTY`).
//! 2. A `Map`, a `List`, a `Set` or a `byte[]` is an aggregate:
//!    - a list, set or array comes whole from the first source that has the name itself (a
//!      comma-separated value, split and trimmed; an empty value is an empty collection) or
//!      its `[0]` (then `[1]`, … from that source until one is missing); an element of that
//!      source after a gap fails with `UnboundConfigurationPropertiesException`
//!      (config.collection.001, .002);
//!    - a map takes, from every source, each name beneath it: its key is the next element
//!      in its original form, or for a map of scalars every remaining element joined with
//!      `.` when the value converts, and an entry is bound once, from all sources, the first
//!      time its key is met (config.collection.003-.005, config.relaxed.008);
//!    - a collection is bound into the getter's instance (so a getter-only collection binds,
//!      config.collection.006), and a map merges into the getter's.
//! 3. A scalar has its placeholders resolved leniently, then is converted
//!    ([`crate::convert`]); an empty value that converts to Java's `null` is not bound and
//!    leaves the property as it is (config.coerce.005, .011, .020).
//! 4. When no converter takes the value and the target is a properties class, the class's
//!    own properties are bound instead, and the conversion failure is reported only when
//!    none bound (config.object.003, .004). An object is created only when one of its
//!    properties binds; an object the getter already returns is bound into
//!    (config.object.001, .002, .005).
//! 5. A bound value for a property with no setter fails with `No setter found for
//!    property: <name>` unless it equals what the getter returns, which an object or a
//!    collection bound into the getter's own instance does, and an object a derived getter
//!    builds on every call never does (config.unknown.005, .006, .008).
//!
//! A failure is a `BindException` for the innermost name whose bind threw, naming the
//! binder context's configuration property at that moment ([`BindException`]); Spring's
//! `JavaBeanBinder` clears that property after each bean property, so a failure of an object
//! after its own properties were bound names no property (config.object.003,
//! config.unknown.006, .008).
//!
//! [`bind_all`] binds the nine starter beans as HAPI binds them: `AppProperties` and
//! Spring Boot's `ElasticsearchProperties` by the starter's conditions
//! (`Binder.get(environment).bind(prefix, Class)`, no bind handler), the other eight by
//! `ConfigurationPropertiesBinder` (`ignoreUnknownFields=true`, `ignoreInvalidFields=false`),
//! each over the same sources, so a key beneath two prefixes binds both beans
//! (config.dump.002, config.error.008).
//!
//! What is not ported, because no starter class needs it: constructor binding
//! (`ValueObjectBinder`), recursive data objects, `@Name`, `Properties` and `EnumMap`
//! targets, and maps of collections. Binding beneath a `String` property is never a bean
//! (in Spring Boot, `java.lang.String`'s own getters `isEmpty`, `isBlank` and `getBytes`
//! would be bound as setter-less properties: `tasks/blockers.md`, findings from task 17).

mod error;
mod value;

#[cfg(test)]
mod tests;

use std::sync::Arc;

pub use error::{BindCause, BindError, BindException, BindTarget};
pub(crate) use value::write_string as write_json_string;
pub use value::{BeanValue, Bound};

use crate::convert::{self, Converted, JavaType};
use crate::descriptor::{
    Access, BeanDescriptor, ELASTICSEARCH_BEAN, PROPERTIES_BEANS, PropertyDescriptor, Quirk,
};
use crate::name::{ConfigurationPropertyName, Form};
use crate::placeholder::{PlaceholderError, PropertySources};
use crate::sources::mapped::{ConfigurationProperty, ConfigurationPropertySource, PropertyState};
use crate::value::JavaValue;

/// The bind handler a bean is bound with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handler {
    /// `BindHandler.DEFAULT`: `Binder.get(environment).bind(prefix, Class)`, as the starter's
    /// conditions bind `AppProperties` (`OnPartitionModeEnabled`, `OnCorsPresent`) and
    /// `ElasticsearchProperties` (`ElasticConfigCondition`). The target has no instance, so
    /// the result is `None` when nothing binds; a value at the prefix itself is converted and
    /// fails when nothing binds beneath it (config.gate.024).
    Condition,
    /// `ConfigurationPropertiesBinder`'s handler for `@ConfigurationProperties` beans:
    /// `IgnoreTopLevelConverterNotFoundBindHandler` and `ConfigurationPropertiesBindHandler`
    /// (`NO_DIRECT_PROPERTY` for `@ConfigurationProperties` classes). The target is the bean's
    /// instance, named with its CGLIB class when [`BeanDescriptor::cglib`].
    ConfigurationProperties,
}

/// The value a target's getter supplies (`Bindable.getValue()`).
#[derive(Clone, Copy, Debug)]
enum Supplied<'v> {
    /// No getter.
    None,
    /// The getter returns this.
    Value(&'v Bound),
    /// The getter builds a new object at its class defaults on every call.
    Fresh,
}

/// A `Bindable`.
#[derive(Clone, Copy, Debug)]
struct Target<'v> {
    ty: JavaType,
    supplied: Supplied<'v>,
    /// Named with its CGLIB class (a top-level bean instance).
    proxy: bool,
}

impl Target<'_> {
    fn bind_target(&self) -> BindTarget {
        BindTarget::of(
            self.ty,
            self.proxy,
            !matches!(self.supplied, Supplied::None),
        )
    }
}

/// An exception inside the binder.
#[derive(Debug)]
enum Failure {
    /// A `BindException`, or Frevo's `DEV-0032` failure: passes through every `bind`.
    Final(BindError),
    /// Any other exception: the `bind` it reaches wraps it in a `BindException`.
    Raw(BindCause),
}

impl From<PlaceholderError> for Failure {
    fn from(e: PlaceholderError) -> Self {
        match e {
            PlaceholderError::Ambiguous(a) => Self::Final(BindError::Ambiguous(a)),
            other => Self::Raw(BindCause::Placeholder(
                other.to_exception().expect("a Spring exception"),
            )),
        }
    }
}

/// `Binder.Context`.
#[derive(Debug)]
struct Context {
    handler: Handler,
    depth: usize,
    /// The one source `withSource` pushed, by index.
    source: Option<usize>,
    property: Option<ConfigurationProperty>,
}

/// A binder over the environment's property sources (`Binder.get(environment)`).
#[derive(Clone, Copy, Debug)]
pub struct Binder<'a> {
    sources: &'a [Arc<ConfigurationPropertySource>],
    placeholders: &'a PropertySources,
}

/// Whether a class is annotated `@ConfigurationProperties`: the nine starter beans and
/// `ElasticsearchProperties`.
fn is_configuration_properties(bean: &'static BeanDescriptor) -> bool {
    PROPERTIES_BEANS.iter().any(|(_, b)| std::ptr::eq(*b, bean))
        || std::ptr::eq(ELASTICSEARCH_BEAN.1, bean)
}

/// The `[i]` element of `root`.
fn indexed(root: &ConfigurationPropertyName, i: usize) -> ConfigurationPropertyName {
    root.append_str(&format!("[{i}]"))
        .expect("an index is a valid name")
}

impl<'a> Binder<'a> {
    /// A binder over these sources, resolving placeholders with their binder resolver
    /// (`PropertySourcesPlaceholdersResolver`, lenient, escape character `\`).
    ///
    /// The `random` source is not consulted for a property: it holds only `random.*`
    /// names, which no properties class binds.
    #[must_use]
    pub fn new(placeholders: &'a PropertySources) -> Self {
        Self {
            sources: placeholders.sources(),
            placeholders,
        }
    }

    /// Binds `bean` at `prefix` with `handler`.
    ///
    /// With [`Handler::Condition`] the result is `None` when nothing bound; with
    /// [`Handler::ConfigurationProperties`] it is the bean's instance, at its class defaults
    /// where nothing bound.
    ///
    /// # Errors
    ///
    /// The `BindException` of the innermost failing name, or `DEV-0032`.
    pub fn bind_bean(
        &self,
        prefix: &str,
        bean: &'static BeanDescriptor,
        handler: Handler,
    ) -> Result<Option<BeanValue>, BindError> {
        let name = ConfigurationPropertyName::of(prefix).expect("a valid prefix");
        let mut ctx = Context {
            handler,
            depth: 0,
            source: None,
            property: None,
        };
        let instance = Bound::Bean(BeanValue::new(bean));
        let target = match handler {
            Handler::Condition => Target {
                ty: JavaType::Bean(bean),
                supplied: Supplied::None,
                proxy: false,
            },
            Handler::ConfigurationProperties => Target {
                ty: JavaType::Bean(bean),
                supplied: Supplied::Value(&instance),
                proxy: bean.cglib,
            },
        };
        match self.bind(&mut ctx, &name, &target, false) {
            Ok(Some(Bound::Bean(b))) => Ok(Some(b)),
            Ok(Some(other)) => panic!("{prefix}: bound as {other:?}"),
            Ok(None) => Ok(match handler {
                Handler::Condition => None,
                Handler::ConfigurationProperties => Some(BeanValue::new(bean)),
            }),
            Err(Failure::Final(e)) => Err(e),
            Err(Failure::Raw(cause)) => unreachable!("bind wraps every cause: {cause:?}"),
        }
    }

    fn sources_of(&self, ctx: &Context) -> &'a [Arc<ConfigurationPropertySource>] {
        match ctx.source {
            Some(i) => &self.sources[i..=i],
            None => self.sources,
        }
    }

    fn resolve(&self, value: &JavaValue) -> Result<JavaValue, Failure> {
        Ok(self.placeholders.resolve_placeholders(value)?)
    }

    fn get(
        source: &ConfigurationPropertySource,
        name: &ConfigurationPropertyName,
    ) -> Result<Option<ConfigurationProperty>, Failure> {
        source
            .get(name)
            .map_err(|e| Failure::Final(BindError::Ambiguous(e)))
    }

    fn any_present(&self, ctx: &Context, name: &ConfigurationPropertyName) -> bool {
        self.sources_of(ctx)
            .iter()
            .any(|s| s.contains_descendant_of(name) == PropertyState::Present)
    }

    /// `Binder.bind(name, target, handler, context, allowRecursiveBinding, false)` with
    /// `handleBindResult` and `handleBindError`.
    fn bind(
        &self,
        ctx: &mut Context,
        name: &ConfigurationPropertyName,
        target: &Target<'_>,
        _allow_recursive_binding: bool,
    ) -> Result<Option<Bound>, Failure> {
        match self.bind_object(ctx, name, target) {
            Ok(bound) => Ok(bound),
            Err(Failure::Raw(cause)) => {
                // `IgnoreTopLevelConverterNotFoundBindHandler.onFailure`.
                if ctx.handler == Handler::ConfigurationProperties
                    && ctx.depth == 0
                    && matches!(&cause, BindCause::Conversion(e) if e.is_converter_not_found())
                {
                    return Ok(None);
                }
                Err(Failure::Final(BindError::Bind(Box::new(BindException {
                    name: name.to_string(),
                    target: target.bind_target(),
                    property: ctx.property.clone(),
                    cause,
                }))))
            }
            Err(e) => Err(e),
        }
    }

    /// `Binder.bindObject`.
    fn bind_object(
        &self,
        ctx: &mut Context,
        name: &ConfigurationPropertyName,
        target: &Target<'_>,
    ) -> Result<Option<Bound>, Failure> {
        // `ConfigurationPropertiesBindHandler.onStart`.
        let no_direct_property = ctx.handler == Handler::ConfigurationProperties
            && matches!(target.ty, JavaType::Bean(b) if is_configuration_properties(b));
        let property = if name.is_empty() || no_direct_property {
            None
        } else {
            self.find_property(ctx, name)?
        };
        // HAPI's environment also holds `servletConfigInitParams`, a source that cannot tell
        // whether it has a name, so this shortcut never applies there; without it every
        // branch below binds nothing for such a name, so the result is the same.
        if property.is_none() && ctx.depth != 0 && !self.any_descendant_of(ctx, name) {
            return Ok(None);
        }
        match target.ty {
            JavaType::Map(value) => {
                ctx.depth += 1;
                let result = self.bind_map(ctx, name, target, value);
                ctx.depth -= 1;
                return result;
            }
            JavaType::List(_) | JavaType::Set(_) | JavaType::ByteArray => {
                ctx.depth += 1;
                let result = self.bind_indexed(ctx, name, target);
                ctx.depth -= 1;
                return result;
            }
            _ => {}
        }
        if let Some(property) = property {
            return match self.bind_property(ctx, target, &property) {
                Err(Failure::Raw(BindCause::Conversion(e))) if e.is_converter_not_found() => {
                    // "We might still be able to bind it using the recursive binders".
                    match self.bind_data_object(ctx, name, target)? {
                        Some(instance) => Ok(Some(instance)),
                        None => Err(Failure::Raw(BindCause::Conversion(e))),
                    }
                }
                other => other,
            };
        }
        self.bind_data_object(ctx, name, target)
    }

    /// Whether any source has, or may have, a name beneath `name`
    /// (`!containsNoDescendantOf`).
    fn any_descendant_of(&self, ctx: &Context, name: &ConfigurationPropertyName) -> bool {
        self.sources_of(ctx)
            .iter()
            .any(|s| s.contains_descendant_of(name) != PropertyState::Absent)
    }

    /// `Binder.findProperty`.
    fn find_property(
        &self,
        ctx: &Context,
        name: &ConfigurationPropertyName,
    ) -> Result<Option<ConfigurationProperty>, Failure> {
        let canonical = name.canonical();
        for source in self.sources_of(ctx) {
            if let Some(property) = source
                .get_canonical(name, &canonical)
                .map_err(|e| Failure::Final(BindError::Ambiguous(e)))?
            {
                return Ok(Some(property));
            }
        }
        Ok(None)
    }

    /// `Binder.bindProperty`.
    fn bind_property(
        &self,
        ctx: &mut Context,
        target: &Target<'_>,
        property: &ConfigurationProperty,
    ) -> Result<Option<Bound>, Failure> {
        ctx.property = Some(property.clone());
        let value = self.resolve(&property.value)?;
        let converted = convert::convert(&value, &target.ty)
            .map_err(|e| Failure::Raw(BindCause::Conversion(e)))?;
        Ok(converted.map(Bound::Value))
    }

    /// `Binder.bindDataObject` with `JavaBeanBinder`.
    fn bind_data_object(
        &self,
        ctx: &mut Context,
        name: &ConfigurationPropertyName,
        target: &Target<'_>,
    ) -> Result<Option<Bound>, Failure> {
        // `isUnbindableBean`, and `Bean.get`'s `isInstantiable`: of the starter's property
        // types only a properties class is a bean (see the module documentation for
        // `String`).
        let JavaType::Bean(bean) = target.ty else {
            return Ok(None);
        };
        ctx.depth += 1;
        let result = self.bind_bean_properties(ctx, name, bean, target);
        ctx.depth -= 1;
        result
    }

    /// `JavaBeanBinder.bind`: each property in turn, into the supplied instance or a new
    /// one; the instance when any bound.
    fn bind_bean_properties(
        &self,
        ctx: &mut Context,
        name: &ConfigurationPropertyName,
        bean: &'static BeanDescriptor,
        target: &Target<'_>,
    ) -> Result<Option<Bound>, Failure> {
        // `BeanSupplier`: the getter's instance, else a new one.
        let mut instance = match target.supplied {
            Supplied::Value(Bound::Bean(b)) => b.clone(),
            _ => BeanValue::new(bean),
        };
        let mut bound = false;
        for i in 0..bean.properties.len() {
            bound |= self.bind_bean_property(ctx, name, &mut instance, i)?;
            ctx.property = None;
        }
        Ok(bound.then_some(Bound::Bean(instance)))
    }

    /// `JavaBeanBinder.bind(beanSupplier, propertyBinder, property)`.
    fn bind_bean_property(
        &self,
        ctx: &mut Context,
        name: &ConfigurationPropertyName,
        instance: &mut BeanValue,
        i: usize,
    ) -> Result<bool, Failure> {
        let property: &'static PropertyDescriptor = &instance.descriptor().properties[i];
        let property_name = name
            .append_str(property.name)
            .expect("a property name is a valid name");
        let supplied = match property.access {
            Access::GetterAndSetter | Access::GetterOnly => Supplied::Value(instance.current(i)),
            Access::SetterOnly => Supplied::None,
            Access::DerivedGetter => Supplied::Fresh,
        };
        let target = Target {
            ty: property.ty,
            supplied,
            proxy: false,
        };
        let Some(bound) = self.bind(ctx, &property_name, &target, false)? else {
            return Ok(false);
        };
        let bound = merge(instance.current(i), property, bound);
        match property.access {
            Access::GetterAndSetter | Access::SetterOnly => {
                let bound = match (property.quirk, &bound) {
                    (Some(Quirk::ZeroIsNull), Bound::Value(Converted::Long(0))) => Bound::Null,
                    _ => bound,
                };
                instance.store(i, bound);
            }
            Access::GetterOnly => {
                if !equals_getter(instance.current(i), property, &bound) {
                    return Err(Failure::Raw(BindCause::NoSetter(property.name.to_owned())));
                }
                instance.store(i, bound);
            }
            Access::DerivedGetter => {
                return Err(Failure::Raw(BindCause::NoSetter(property.name.to_owned())));
            }
        }
        Ok(true)
    }

    /// `IndexedElementsBinder.bindIndexed` for a `List`, a `Set` or a `byte[]`.
    fn bind_indexed(
        &self,
        ctx: &mut Context,
        root: &ConfigurationPropertyName,
        target: &Target<'_>,
    ) -> Result<Option<Bound>, Failure> {
        let (element, aggregate) = match target.ty {
            JavaType::List(e) | JavaType::Set(e) => (*e, JavaType::List(e)),
            _ => (JavaType::PrimitiveByte, JavaType::ByteArray),
        };
        let mut result: Option<Vec<Option<Converted>>> = None;
        for index in 0..self.sources_of(ctx).len() {
            let source_index = ctx.source.unwrap_or(index);
            self.bind_indexed_source(ctx, source_index, root, element, aggregate, &mut result)?;
            if result.is_some() {
                break;
            }
        }
        let Some(elements) = result else {
            return Ok(None);
        };
        Ok(Some(Bound::Value(match target.ty {
            JavaType::Set(_) => {
                let mut unique: Vec<Option<Converted>> = Vec::with_capacity(elements.len());
                for e in elements {
                    if !unique.contains(&e) {
                        unique.push(e);
                    }
                }
                Converted::Set(unique)
            }
            JavaType::ByteArray => Converted::Bytes(
                elements
                    .into_iter()
                    .map(|e| match e {
                        Some(Converted::Byte(b)) => b,
                        _ => 0,
                    })
                    .collect(),
            ),
            _ => Converted::List(elements),
        })))
    }

    fn bind_indexed_source(
        &self,
        ctx: &mut Context,
        source_index: usize,
        root: &ConfigurationPropertyName,
        element: JavaType,
        aggregate: JavaType,
        result: &mut Option<Vec<Option<Converted>>>,
    ) -> Result<(), Failure> {
        let source = &self.sources[source_index];
        if let Some(property) = Self::get(source, root)? {
            ctx.property = Some(property.clone());
            let collection = result.get_or_insert_with(Vec::new);
            // `bindValue`: an empty text is an empty collection.
            if matches!(&property.value, JavaValue::String(s) if s.is_empty()) {
                return Ok(());
            }
            let value = self.resolve(&property.value)?;
            let converted = convert::convert(&value, &aggregate)
                .map_err(|e| Failure::Raw(BindCause::Conversion(e)))?;
            match converted {
                Some(Converted::List(elements) | Converted::Set(elements)) => {
                    collection.extend(elements);
                }
                Some(Converted::Bytes(bytes)) => {
                    collection.extend(bytes.into_iter().map(|b| Some(Converted::Byte(b))));
                }
                Some(other) => collection.push(Some(other)),
                None => {}
            }
            return Ok(());
        }
        let mut known = known_indexed_children(source, root);
        for i in 0.. {
            let name = indexed(root, i);
            let previous = ctx.source.replace(source_index);
            let value = self.bind(
                ctx,
                &name,
                &Target {
                    ty: element,
                    supplied: Supplied::None,
                    proxy: false,
                },
                true,
            );
            ctx.source = previous;
            let Some(value) = value? else {
                break;
            };
            let uniform = name.last_element(Form::Uniform);
            known.retain(|k| *k != uniform);
            let element = match value {
                Bound::Value(v) => v,
                other => panic!("{name}: an element bound as {other:?}"),
            };
            result.get_or_insert_with(Vec::new).push(Some(element));
        }
        // `assertNoUnboundChildren`.
        if known.is_empty() {
            return Ok(());
        }
        let mut unbound: Vec<ConfigurationProperty> = Vec::new();
        for name in source.names() {
            if !root.is_ancestor_of(name) {
                continue;
            }
            let chopped = name.chop(root.len() + 1);
            if chopped.is_last_element_indexed()
                && known.contains(&chopped.last_element(Form::Uniform))
            {
                if let Some(p) = Self::get(source, name)? {
                    if !unbound.iter().any(|u| u.name == p.name) {
                        unbound.push(p);
                    }
                }
            }
        }
        if unbound.is_empty() {
            return Ok(());
        }
        unbound.sort_by(|a, b| a.name.cmp(&b.name));
        Err(Failure::Raw(BindCause::Unbound(unbound)))
    }

    /// `MapBinder.bindAggregate`, then `AggregateBinder.merge` with the getter's map.
    fn bind_map(
        &self,
        ctx: &mut Context,
        root: &ConfigurationPropertyName,
        target: &Target<'_>,
        value_type: &'static JavaType,
    ) -> Result<Option<Bound>, Failure> {
        if !root.is_empty() && !self.any_present(ctx, root) {
            for source in self.sources_of(ctx) {
                if let Some(property) = Self::get(source, root)? {
                    ctx.property = Some(property.clone());
                    let value = self.resolve(&property.value)?;
                    let converted = convert::convert(&value, &target.ty)
                        .map_err(|e| Failure::Raw(BindCause::Conversion(e)))?;
                    return Ok(converted.map(|c| match c {
                        Converted::Map(entries) => Bound::Map(
                            entries
                                .into_iter()
                                .map(|(k, v)| (k, Bound::Value(v)))
                                .collect(),
                        ),
                        other => Bound::Value(other),
                    }));
                }
            }
        }
        let mut map: Vec<(String, Bound)> = Vec::new();
        let sources = self.sources_of(ctx);
        for source in sources {
            for name in source.names() {
                if !root.is_empty() && !root.is_ancestor_of(name) {
                    continue;
                }
                let entry = self.entry_name(source, root, name, value_type)?;
                let key = key_name(root, &entry);
                if map.iter().any(|(k, _)| *k == key) {
                    continue;
                }
                let value_target = Target {
                    ty: *value_type,
                    supplied: Supplied::None,
                    proxy: false,
                };
                // `computeIfAbsent`: a `null` value records nothing.
                if let Some(value) = self.bind(ctx, &entry, &value_target, true)? {
                    map.push((key, value));
                }
            }
        }
        Ok((!map.is_empty()).then_some(Bound::Map(map)))
    }

    /// `EntryBinder.getEntryName`.
    fn entry_name(
        &self,
        source: &ConfigurationPropertySource,
        root: &ConfigurationPropertyName,
        name: &ConfigurationPropertyName,
        value_type: &JavaType,
    ) -> Result<ConfigurationPropertyName, Failure> {
        if !root.is_parent_of(name) && !self.is_scalar_value(source, name, value_type)? {
            return Ok(name.chop(root.len() + 1));
        }
        Ok(name.clone())
    }

    /// `EntryBinder.isScalarValue`: a `java.lang` or enum value type, and a value that
    /// converts to it.
    fn is_scalar_value(
        &self,
        source: &ConfigurationPropertySource,
        name: &ConfigurationPropertyName,
        value_type: &JavaType,
    ) -> Result<bool, Failure> {
        let java_lang = matches!(
            value_type,
            JavaType::String
                | JavaType::Boolean
                | JavaType::Integer
                | JavaType::Long
                | JavaType::Enum(_)
        );
        if !java_lang {
            return Ok(false);
        }
        let Some(property) = Self::get(source, name)? else {
            return Ok(false);
        };
        let value = self.resolve(&property.value)?;
        Ok(convert::can_convert_value(&value, value_type))
    }
}

/// `getKnownIndexedChildren`: the uniform forms of the indexes directly beneath `root` in
/// `source`.
fn known_indexed_children(
    source: &ConfigurationPropertySource,
    root: &ConfigurationPropertyName,
) -> Vec<String> {
    let mut known: Vec<String> = Vec::new();
    for name in source.names() {
        if !root.is_ancestor_of(name) {
            continue;
        }
        let chopped = name.chop(root.len() + 1);
        if chopped.is_last_element_indexed() {
            let element = chopped.last_element(Form::Uniform);
            if !known.contains(&element) {
                known.push(element);
            }
        }
    }
    known
}

/// `EntryBinder.getKeyName`: the elements after `root`, in their original form, joined
/// with `.`.
fn key_name(root: &ConfigurationPropertyName, entry: &ConfigurationPropertyName) -> String {
    (root.len()..entry.len())
        .map(|i| entry.element(i, Form::Original))
        .collect::<Vec<_>>()
        .join(".")
}

/// `AggregateBinder.merge`: a bound map into the getter's map (its entries, then the bound
/// ones over them); a collection or array replaces the getter's.
fn merge(current: &Bound, property: &PropertyDescriptor, bound: Bound) -> Bound {
    match (property.access, current, bound) {
        (
            Access::GetterAndSetter | Access::GetterOnly,
            Bound::Map(existing),
            Bound::Map(additional),
        ) => {
            let mut merged = existing.clone();
            for (k, v) in additional {
                match merged.iter_mut().find(|(k2, _)| *k2 == k) {
                    Some(slot) => slot.1 = v,
                    None => merged.push((k, v)),
                }
            }
            Bound::Map(merged)
        }
        (_, _, bound) => bound,
    }
}

/// `bound.equals(value.get())` for a property with no setter: an object, collection or map
/// bound into the getter's own instance is that instance; a scalar compares by value.
fn equals_getter(current: &Bound, property: &PropertyDescriptor, bound: &Bound) -> bool {
    match (current, property.ty) {
        (Bound::Null, _) => false,
        (
            _,
            JavaType::Bean(_)
            | JavaType::Map(_)
            | JavaType::List(_)
            | JavaType::Set(_)
            | JavaType::ByteArray,
        ) => true,
        (current, _) => current == bound,
    }
}

/// A bean that failed to bind, and how.
#[derive(Clone, Debug, PartialEq)]
pub struct BeanBindFailure {
    /// The prefix it was bound at.
    pub prefix: &'static str,
    /// Its class.
    pub bean: &'static BeanDescriptor,
    /// The handler it was bound with: [`Handler::Condition`] for `AppProperties` and
    /// `ElasticsearchProperties` (a starter condition's binder), else the bean's own.
    pub handler: Handler,
    /// Why.
    pub error: BindError,
}

impl BeanBindFailure {
    /// The Spring bean name of a bean bound by `ConfigurationPropertiesBinder`
    /// (`Introspector.decapitalize` of the simple class name: `cqlProperties`).
    #[must_use]
    pub fn bean_name(&self) -> String {
        let simple = self.simple_class_name();
        let mut chars = simple.chars();
        let second_upper = simple.chars().nth(1).is_some_and(char::is_uppercase);
        match chars.next() {
            Some(first) if !second_upper => first.to_lowercase().chain(chars).collect(),
            _ => simple.to_owned(),
        }
    }

    /// The simple class name (`CqlProperties`).
    #[must_use]
    pub fn simple_class_name(&self) -> &'static str {
        let class = self.bean.class;
        let simple = class.rsplit('.').next().unwrap_or(class);
        simple.rsplit('$').next().unwrap_or(simple)
    }
}

/// The starter's properties as HAPI binds them.
#[derive(Clone, Debug, PartialEq)]
pub struct BoundProperties {
    /// The nine beans at their prefixes, in the document's order ([`PROPERTIES_BEANS`]).
    pub beans: Vec<(&'static str, BeanValue)>,
    /// What the starter's conditions see of `AppProperties`: `None` when no `hapi.fhir.*`
    /// property bound (`OnPartitionModeEnabled`, `OnCorsPresent`).
    pub app_condition: Option<BeanValue>,
    /// `ElasticsearchProperties` as `ElasticConfigCondition` binds it: `None` when no
    /// `spring.elasticsearch.*` property bound (config.gate.020).
    pub elasticsearch: Option<BeanValue>,
}

impl BoundProperties {
    /// The bean bound at `prefix`.
    #[must_use]
    pub fn bean(&self, prefix: &str) -> Option<&BeanValue> {
        self.beans
            .iter()
            .find(|(p, _)| *p == prefix)
            .map(|(_, b)| b)
    }

    /// The `properties` member of the effective-configuration document (config.dump.002):
    /// one object per bean, with the e-mail password redacted (config.dump.005).
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::from("{");
        for (i, (prefix, bean)) in self.beans.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            value::write_string(&mut out, prefix);
            out.push(':');
            if i == 0 {
                redacted(bean).write_json(&mut out);
            } else {
                bean.write_json(&mut out);
            }
        }
        out.push('}');
        out
    }
}

/// `AppProperties` with `subscription.email.password` as `******` when it has text
/// (config.dump.005).
fn redacted(app: &BeanValue) -> BeanValue {
    let mut app = app.clone();
    if let Some(Bound::Bean(subscription)) = app.get_mut("subscription") {
        if let Some(Bound::Bean(email)) = subscription.get_mut("email") {
            if let Some(Bound::Value(Converted::String(password))) = email.get_mut("password") {
                if !password.is_empty() {
                    "******".clone_into(password);
                }
            }
        }
    }
    app
}

/// The order in which HAPI creates the eight `@ConfigurationProperties` beans other than
/// `AppProperties`, as far as the record shows it (config.error.008): a key beneath
/// `hapi.fhir.cr.caregaps` fails in `careGapsProperties` and not `crProperties`, one beneath
/// `hapi.fhir.cr.cql.compiler` in `cqlCompilerProperties`, one beneath
/// `hapi.fhir.cr.cql.data` in `cqlData`, and one beneath `hapi.fhir.cr.cql.runtime` or
/// `hapi.fhir.cr.cql.retrieve-settings` in `cqlProperties`, none in `crProperties`; and one
/// beneath `hapi.fhir.cr.cql.terminology` in `cqlProperties`, not `cqlTerminologyProperties`
/// (config.error.012). Where the record does not order two beans no key fails in both.
const BEAN_ORDER: [&str; 8] = [
    "hapi.fhir.cdshooks",
    "hapi.fhir.cr.caregaps",
    "hapi.fhir.cr.cql.compiler",
    "hapi.fhir.cr.cql.data",
    "hapi.fhir.cr.cql",
    "hapi.fhir.cr.cql.terminology",
    "hapi.fhir.cr.cql.runtime",
    "hapi.fhir.cr",
];

/// Binds the starter's properties over `sources` as HAPI does, and fails as HAPI fails
/// first: `AppProperties` (bound by the starter's conditions while the components are
/// scanned), then `ElasticsearchProperties` (`ElasticConfigCondition`; config.error.008's
/// `order-*` cases), then the other eight beans in HAPI's creation order.
///
/// # Errors
///
/// The first bean that fails, with its `BindException` or `DEV-0032`.
pub fn bind_all(sources: &PropertySources) -> Result<BoundProperties, BeanBindFailure> {
    let app_condition = bind_app_condition(sources)?;
    let elasticsearch = bind_elasticsearch_condition(sources)?;
    bind_properties_beans(sources, app_condition, elasticsearch)
}

fn fail(
    prefix: &'static str,
    bean: &'static BeanDescriptor,
    handler: Handler,
) -> impl FnOnce(BindError) -> BeanBindFailure {
    move |error| BeanBindFailure {
        prefix,
        bean,
        handler,
        error,
    }
}

/// `AppProperties` as the starter's conditions bind it (`OnPartitionModeEnabled`,
/// `OnCorsPresent`, `OnImplementationGuidesPresent`, `OnRemoteTerminologyPresent`):
/// `Binder.get(environment).bind("hapi.fhir", AppProperties.class).orElse(null)`.
///
/// # Errors
///
/// Its `BindException`, or `DEV-0032`.
pub fn bind_app_condition(sources: &PropertySources) -> Result<Option<BeanValue>, BeanBindFailure> {
    let (prefix, app) = PROPERTIES_BEANS[0];
    Binder::new(sources)
        .bind_bean(prefix, app, Handler::Condition)
        .map_err(fail(prefix, app, Handler::Condition))
}

/// `ElasticsearchProperties` as `ElasticConfigCondition` binds it (config.gate.020, .024).
///
/// # Errors
///
/// Its `BindException`, or `DEV-0032`.
pub fn bind_elasticsearch_condition(
    sources: &PropertySources,
) -> Result<Option<BeanValue>, BeanBindFailure> {
    let (prefix, es) = ELASTICSEARCH_BEAN;
    Binder::new(sources)
        .bind_bean(prefix, es, Handler::Condition)
        .map_err(fail(prefix, es, Handler::Condition))
}

/// The eight `@ConfigurationProperties` beans other than `AppProperties`, bound by
/// `ConfigurationPropertiesBinder` in HAPI's creation order once the conditions have bound
/// `AppProperties` and `ElasticsearchProperties` (`app_condition`, `elasticsearch`).
///
/// # Errors
///
/// The first bean that fails.
pub fn bind_properties_beans(
    sources: &PropertySources,
    app_condition: Option<BeanValue>,
    elasticsearch: Option<BeanValue>,
) -> Result<BoundProperties, BeanBindFailure> {
    let binder = Binder::new(sources);
    let (app_prefix, app) = PROPERTIES_BEANS[0];
    let mut others: Vec<(&'static str, BeanValue)> = Vec::with_capacity(BEAN_ORDER.len());
    for prefix in BEAN_ORDER {
        let (prefix, bean) = *PROPERTIES_BEANS
            .iter()
            .find(|(p, _)| *p == prefix)
            .expect("one of the nine beans");
        let value = binder
            .bind_bean(prefix, bean, Handler::ConfigurationProperties)
            .map_err(fail(prefix, bean, Handler::ConfigurationProperties))?
            .expect("a bean instance");
        others.push((prefix, value));
    }
    let mut beans = Vec::with_capacity(PROPERTIES_BEANS.len());
    beans.push((
        app_prefix,
        app_condition.clone().unwrap_or_else(|| BeanValue::new(app)),
    ));
    for (prefix, _) in &PROPERTIES_BEANS[1..] {
        let i = others.iter().position(|(p, _)| p == prefix).expect("bound");
        beans.push(others.swap_remove(i));
    }
    Ok(BoundProperties {
        beans,
        app_condition,
        elasticsearch,
    })
}
